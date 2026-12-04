"""Parameter-Schema von `vllm serve` im Austauschformat von vllm-deck (Format 1).

Liest das argparse-Objekt der installierten vLLM-Version aus (ENG-003/AK1). Geprüft an
vLLM 0.34.0; Importpfade älterer Versionen werden ersatzweise versucht. Das Ergebnis steht
in einer Zeile hinter der Marke, damit Log-Ausgaben von vLLM nicht stören.
"""
import argparse
import json
import sys

MARKER = "@@VLLM_DECK_SCHEMA@@"


def build_parser():
    # vLLM (geprüft an 0.34.0) erzeugt Hilfetexte nur, wenn "--help" in sys.argv vorkommt
    # (IS_ARGPARSE in vllm/engine/arg_utils.py); bei genau "serve --help" fehlt dagegen
    # --model (ebd.). "--help=all" entspricht dem Hilfeaufruf und liefert beides.
    sys.argv = ["vllm", "serve", "--help=all"]
    try:
        from vllm.utils.argparse_utils import FlexibleArgumentParser
    except ImportError:
        from vllm.utils import FlexibleArgumentParser
    try:
        from vllm.entrypoints.common.cli_args import make_arg_parser
    except ImportError:
        from vllm.entrypoints.openai.cli_args import make_arg_parser
    return make_arg_parser(FlexibleArgumentParser(prog="vllm serve"))


def inner_type(t):
    """Folgt Hüllfunktionen wie optional_type(int) bis zu int, float oder str."""
    for _ in range(6):
        if t in (int, float, str):
            return t
        nxt = None
        for cell in getattr(t, "__closure__", None) or ():
            try:
                value = cell.cell_contents
            except ValueError:
                continue
            if callable(value):
                nxt = value
                break
        if nxt is None:
            return None
        t = nxt
    return None


def json_default(value):
    if value is argparse.SUPPRESS or value is None:
        return None
    try:
        json.dumps(value)
        return value
    except (TypeError, ValueError):
        return str(value)


def describe(action, group_title, deprecated_actions):
    name_of_type = getattr(action.type, "__name__", "")
    entry = {}
    if action.nargs == 0:
        negatives = set(getattr(action, "negative_option_strings", ()) or ())
        visible = list(getattr(action, "visible_option_strings", action.option_strings))
        if not negatives:
            negatives = {s for s in visible if s.startswith("--no-")}
        positives = [s for s in visible if s not in negatives]
        negation = [s for s in visible if s in negatives]
        entry["type"] = "bool"
        if negation:
            entry["negation"] = negation[0]
    else:
        positives = list(action.option_strings)
        if action.choices:
            choices = [str(c) for c in action.choices]
            entry["type"] = "string_list" if action.nargs in ("+", "*") else "enum"
            entry["choices"] = choices
        elif action.nargs in ("+", "*"):
            entry["type"] = "string_list"
        elif name_of_type in ("loads", "parse_dataclass") or isinstance(action.default, dict):
            entry["type"] = "json"
        elif name_of_type == "human_readable_int":
            entry["type"] = "integer"
        else:
            inner = inner_type(action.type)
            entry["type"] = {int: "integer", float: "float"}.get(inner, "string")
    longs = [s for s in positives if s.startswith("--")] or positives
    if not longs:
        return None
    entry["name"] = longs[0]
    entry["aliases"] = [s for s in positives if s != longs[0]]
    default = json_default(action.default)
    if default is not None:
        entry["default"] = default
    help_text = "" if action.help in (None, argparse.SUPPRESS) else str(action.help)
    entry["help"] = help_text
    entry["deprecated"] = bool(
        getattr(action, "deprecated", False)
        or action in deprecated_actions
        or any(s in deprecated_actions for s in action.option_strings)
        or type(action).__name__.startswith("Deprecated")
        or help_text.lstrip().lower().startswith(("deprecated", "[deprecated]"))
    )
    entry["group"] = group_title
    return entry


def main():
    parser = build_parser()
    titles = {}
    for group in parser._action_groups:
        for action in group._group_actions:
            titles[id(action)] = group.title
    params, seen = [], set()
    for action in parser._actions:
        if not action.option_strings or isinstance(action, argparse._HelpAction):
            continue
        deprecated_actions = getattr(parser, "_deprecated", None) or set()
        entry = describe(action, titles.get(id(action)), deprecated_actions)
        if entry is None or entry["name"] in seen:
            continue
        entry["aliases"] = [a for a in entry["aliases"] if a not in seen]
        if entry.get("negation") in seen:
            entry.pop("negation")
        seen.add(entry["name"])
        seen.update(entry["aliases"])
        if "negation" in entry:
            seen.add(entry["negation"])
        params.append(entry)
    schema = {"format": 1, "sections": [{"key": "", "repeatable": False, "params": params}]}
    sys.stdout.write("\n" + MARKER + json.dumps(schema, ensure_ascii=False) + "\n")


main()
