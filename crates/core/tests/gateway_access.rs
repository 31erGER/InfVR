//! Schutz des Modell-Endpunkts ohne E/A (GW-015): Host, Origin, seitenfremde Anfragen,
//! Zugangsschlüssel und erlaubte Herkünfte.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::app_settings::{AppSettings, Setting};
use infvr_core::gateway::access::{AccessRules, Denied, RequestMeta, check, host_name};
use serde_json::json;

fn meta(host: &str) -> RequestMeta<'_> {
    RequestMeta {
        host: Some(host),
        ..RequestMeta::default()
    }
}

fn rules() -> AccessRules {
    AccessRules::default()
}

/// GW-015/AK1: Nur die Loopback-Namen, gleich mit welchem Port.
#[test]
fn gw_015_ak1_host_nur_loopback_namen() {
    for host in [
        "127.0.0.1:8788",
        "localhost:8788",
        "LOCALHOST:9000",
        "[::1]:8788",
        "127.0.0.1",
        "localhost",
    ] {
        assert_eq!(check(&rules(), &meta(host)), Ok(None), "{host}");
    }
    for host in [
        "angreifer.example:8788",
        "127.0.0.1.nip.io:8788",
        "localhost.example",
        "192.168.1.5:8788",
        "",
    ] {
        assert!(
            matches!(check(&rules(), &meta(host)), Err(Denied::Host(_))),
            "{host}"
        );
    }
    // ohne Host
    assert!(matches!(
        check(&rules(), &RequestMeta::default()),
        Err(Denied::Host(_))
    ));
}

/// GW-015/AK1: Die im Server-Modus erlaubten Namen gelten auch hier, ohne ihren Port.
#[test]
fn gw_015_ak1_erlaubte_namen_des_server_modus() {
    let r = AccessRules {
        extra_hosts: vec!["server.lan:8787".into(), "Infvr.Example".into()],
        ..rules()
    };
    assert_eq!(check(&r, &meta("server.lan:8788")), Ok(None));
    assert_eq!(check(&r, &meta("infvr.example")), Ok(None));
    assert!(matches!(
        check(&r, &meta("anderer.lan:8788")),
        Err(Denied::Host(_))
    ));
    assert_eq!(host_name("[::1]:8788"), "[::1]");
    assert_eq!(host_name("Server.LAN:1"), "server.lan");
    assert_eq!(host_name("server.lan"), "server.lan");
}

/// GW-015/AK2: Fremde Herkunft und seitenfremde Anfragen werden abgewiesen, auch ohne
/// Vorabanfrage (`text/plain`) und für jede Methode.
#[test]
fn gw_015_ak2_fremde_herkunft() {
    let m = RequestMeta {
        origin: Some("https://angreifer.example"),
        ..meta("127.0.0.1:8788")
    };
    assert!(matches!(check(&rules(), &m), Err(Denied::Origin(_))));
    // auch eine lokale Seite ist ohne Erlaubnis fremd
    let m = RequestMeta {
        origin: Some("http://localhost:3000"),
        ..meta("localhost:8788")
    };
    assert!(matches!(check(&rules(), &m), Err(Denied::Origin(_))));
    let m = RequestMeta {
        origin: Some("null"),
        ..meta("127.0.0.1:8788")
    };
    assert!(matches!(check(&rules(), &m), Err(Denied::Origin(_))));
    let m = RequestMeta {
        sec_fetch_site: Some("cross-site"),
        ..meta("127.0.0.1:8788")
    };
    assert!(matches!(check(&rules(), &m), Err(Denied::CrossSite)));
    // gleiche Herkunft ohne Origin, wie ein Browser sie bei GET kennzeichnet
    let m = RequestMeta {
        sec_fetch_site: Some("same-origin"),
        ..meta("127.0.0.1:8788")
    };
    assert_eq!(check(&rules(), &m), Ok(None));
}

/// GW-015/AK3: Eine erlaubte Herkunft wird angenommen und für CORS zurückgegeben.
#[test]
fn gw_015_ak3_erlaubte_herkunft() {
    let r = AccessRules {
        origins: vec!["http://localhost:3000".into()],
        ..rules()
    };
    for origin in [
        "http://localhost:3000",
        "HTTP://LOCALHOST:3000",
        "http://localhost:3000/",
    ] {
        let m = RequestMeta {
            origin: Some(origin),
            sec_fetch_site: Some("same-site"),
            ..meta("localhost:8788")
        };
        assert_eq!(check(&r, &m), Ok(Some(origin.to_string())), "{origin}");
    }
    let m = RequestMeta {
        origin: Some("http://localhost:3001"),
        ..meta("localhost:8788")
    };
    assert!(matches!(check(&r, &m), Err(Denied::Origin(_))));
}

/// GW-015/AK4: Mit Zugangsschlüssel braucht eine Anfrage über einen anderen als einen
/// Loopback-Namen den Schlüssel; über die Loopback-Namen nicht.
#[test]
fn gw_015_ak4_zugangsschluessel() {
    let r = AccessRules {
        extra_hosts: vec!["server.lan".into()],
        key: Some("geheim-123".into()),
        ..rules()
    };
    assert_eq!(check(&r, &meta("127.0.0.1:8788")), Ok(None));
    assert_eq!(check(&r, &meta("server.lan:8788")), Err(Denied::Key));
    let m = RequestMeta {
        authorization: Some("Bearer falsch"),
        ..meta("server.lan:8788")
    };
    assert_eq!(check(&r, &m), Err(Denied::Key));
    let m = RequestMeta {
        authorization: Some("Bearer geheim-123"),
        ..meta("server.lan:8788")
    };
    assert_eq!(check(&r, &m), Ok(None));
    // ohne Schlüssel genügt der erlaubte Name
    let r = AccessRules { key: None, ..r };
    assert_eq!(check(&r, &meta("server.lan:8788")), Ok(None));
}

/// GW-015/AK5: Die Meldung nennt Grund und Einstellung, nie den Schlüssel.
#[test]
fn gw_015_ak5_meldung() {
    let host = Denied::Host("angreifer.example".into()).to_string();
    assert!(
        host.contains("angreifer.example") && host.contains("INFVR_ERLAUBTE_NAMEN"),
        "{host}"
    );
    let origin = Denied::Origin("https://x.example".into()).to_string();
    assert!(
        origin.contains("https://x.example") && origin.contains("Erlaubte Herkünfte"),
        "{origin}"
    );
    assert!(Denied::CrossSite.to_string().contains("seitenfremd"));
    let key = Denied::Key.to_string();
    assert!(
        key.contains("INFVR_ZUGANG") && key.contains("Bearer"),
        "{key}"
    );
    let r = AccessRules {
        key: Some("geheim-123".into()),
        ..rules()
    };
    assert!(!format!("{r:?}").contains("geheim-123"));
    assert_eq!(Denied::Key.status(), 401);
    assert_eq!(Denied::CrossSite.status(), 403);
}

/// GW-015/AK6: Die erlaubten Herkünfte sind eine Einstellung mit Prüfung und Zurücksetzen.
#[test]
fn gw_015_ak6_einstellung_erlaubte_herkuenfte() {
    let mut s = AppSettings::default();
    assert!(s.gateway_allowed_origins.is_empty());
    s.set(
        Setting::GatewayAllowedOrigins,
        &json!(["http://localhost:3000", "https://chat.example:8443"]),
    )
    .unwrap();
    assert_eq!(s.gateway_allowed_origins.len(), 2);
    for bad in [
        json!(["localhost:3000"]),
        json!(["http://localhost:3000/pfad"]),
        json!(["*"]),
        json!("http://localhost:3000"),
    ] {
        assert!(
            s.set(Setting::GatewayAllowedOrigins, &bad).is_err(),
            "{bad}"
        );
    }
    assert_eq!(s.gateway_allowed_origins.len(), 2);
    let text = s.to_toml().unwrap();
    assert_eq!(AppSettings::from_toml(&text).unwrap(), s);
    s.reset(Setting::GatewayAllowedOrigins);
    assert!(s.gateway_allowed_origins.is_empty());
}
