//! Belegte Ports und ihre Besitzer ermitteln (PROC-007/AK2), über `/proc`, ohne selbst einen
//! Port zu öffnen.

/// Ein lauschender TCP-Port mit dem Prozess, der ihn hält – soweit ermittelbar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortOwner {
    pub pid: Option<u32>,
    pub command: Option<String>,
}

fn listening_inodes(port: u16) -> Vec<u64> {
    let mut out = Vec::new();
    for file in ["/proc/net/tcp", "/proc/net/tcp6"] {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for line in text.lines().skip(1) {
            let f: Vec<&str> = line.split_whitespace().collect();
            let local_port = f
                .get(1)
                .and_then(|a| a.rsplit_once(':'))
                .and_then(|(_, p)| u16::from_str_radix(p, 16).ok());
            if local_port == Some(port) && f.get(3) == Some(&"0A") {
                if let Some(inode) = f.get(9).and_then(|i| i.parse().ok()) {
                    out.push(inode);
                }
            }
        }
    }
    out
}

fn owner_of(inode: u64) -> PortOwner {
    let needle = format!("socket:[{inode}]");
    let Ok(procs) = std::fs::read_dir("/proc") else {
        return PortOwner {
            pid: None,
            command: None,
        };
    };
    for entry in procs.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|s| s.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(fds) = std::fs::read_dir(entry.path().join("fd")) else {
            continue;
        };
        let owns = fds
            .flatten()
            .filter_map(|fd| std::fs::read_link(fd.path()).ok())
            .any(|l| l.to_string_lossy() == needle);
        if owns {
            let command = std::fs::read_to_string(entry.path().join("comm"))
                .ok()
                .map(|c| c.trim().to_string());
            return PortOwner {
                pid: Some(pid),
                command,
            };
        }
    }
    PortOwner {
        pid: None,
        command: None,
    }
}

/// `Some`, wenn auf dem Port bereits jemand lauscht.
pub fn port_owner(port: u16) -> Option<PortOwner> {
    listening_inodes(port).first().map(|i| owner_of(*i))
}
