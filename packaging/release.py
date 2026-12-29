#!/usr/bin/env python3
"""Versions, nouveautés et branches de version de Cracotte (docs/versions.md).

  release.py version               la version de Cargo.toml
  release.py check [--branch B]    ce commit peut-il être publié ?
  release.py notes                 les nouveautés depuis la dernière version, en Markdown
  release.py prepare [VERSION]     la branche de version, depuis develop, et sa pull request vers master
  release.py finish                ramène une version publiée dans develop, par une pull request

prepare et finish travaillent dans une copie temporaire : la branche courante et ses changements
ne bougent pas. Avec --dry-run, ils montrent ce qu'ils feraient et n'envoient rien. notes, prepare
et finish demandent GitHub CLI (gh), connecté. Repris de Kernal Studio.
"""

import argparse
import contextlib
import datetime
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
METAINFO = "packaging/linux/cracotte.metainfo.xml"
VERSION_LINE = re.compile(r'(\[package\][^\[]*?\nversion = ")(\d+\.\d+\.\d+)(")')
# Les pull requests de ces branches ne changent que des numéros : pas dans les nouveautés.
RELEASE_BRANCH = "release/"
SECTIONS = [("enhancement", "Nouveautés"), ("bug", "Corrections"), ("documentation", "Documentation")]
OTHER = "Autres changements"
# Les mots que reconnaît GitHub, comme dans "Closes #15".
CLOSING = re.compile(r"\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?):?\s+#(\d+)\b", re.IGNORECASE)


def run(*command, cwd=ROOT):
    done = subprocess.run(command, cwd=cwd, stdout=subprocess.PIPE, text=True)
    if done.returncode:
        sys.exit(f"Échec : {' '.join(command[:4])}")
    return done.stdout.strip()


def parse(version):
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        sys.exit(f"Pas une version (X.Y.Z) : {version}")
    return tuple(int(n) for n in version.split("."))


def read_version(root=ROOT):
    found = VERSION_LINE.search((root / "Cargo.toml").read_text(encoding="utf-8"))
    if not found:
        sys.exit("Pas de version dans [package] de Cargo.toml.")
    return found[2]


def tags(cwd=ROOT):
    return [t for t in run("git", "tag", "--list", "v*", cwd=cwd).split() if re.fullmatch(r"v\d+\.\d+\.\d+", t)]


def last_tag(commit, cwd=ROOT):
    """Dernière version que contient `commit`."""
    merged = run("git", "tag", "--merged", commit, "--list", "v*", cwd=cwd).split()
    merged = [t for t in merged if re.fullmatch(r"v\d+\.\d+\.\d+", t)]
    return max(merged, key=lambda t: parse(t[1:]), default=None)


def next_version(last, current, labels):
    """Une nouveauté monte MINEUR, des corrections seules CORRECTIF ; `current` pour la première."""
    if last is None:
        return current
    major, minor, patch = parse(last)
    return f"{major}.{minor + 1}.0" if "enhancement" in labels else f"{major}.{minor}.{patch + 1}"


def pull_requests(commit, since, cwd=ROOT):
    """Pull requests fusionnées que `commit` a et que `since` n'a pas, les plus anciennes d'abord."""
    span = f"{since}..{commit}" if since else commit
    commits = set(run("git", "rev-list", span, cwd=cwd).split())
    fields = "number,title,url,labels,mergeCommit,headRefName,body,closingIssuesReferences"
    merged = json.loads(run("gh", "pr", "list", "--state", "merged", "--limit", "1000", "--json", fields, cwd=cwd))
    return sorted(
        (
            p
            for p in merged
            if (p["mergeCommit"] or {}).get("oid") in commits and not p["headRefName"].startswith(RELEASE_BRANCH)
        ),
        key=lambda p: p["number"],
    )


def label_names(pull):
    return {label["name"] for label in pull["labels"]}


def closed_issues(pulls):
    """Issues que ferment ces pull requests. GitHub ne lie celles que nomme le texte que si la
    pull request vise la branche par défaut, et celles-ci visent develop : le texte est lu aussi."""
    linked = {i["number"] for p in pulls for i in p["closingIssuesReferences"]}
    return sorted(linked | {int(n) for p in pulls for n in CLOSING.findall(p["body"])})


def changelog(pulls, since, version, repository):
    sections = {title: [] for _, title in SECTIONS} | {OTHER: []}
    for p in pulls:
        title = next((title for label, title in SECTIONS if label in label_names(p)), OTHER)
        sections[title].append(f"- {p['title']} ([#{p['number']}]({p['url']}))")
    text = "".join(f"## {title}\n\n" + "\n".join(lines) + "\n\n" for title, lines in sections.items() if lines)
    if not pulls:
        text = "Aucune pull request dans cette version.\n\n" if since else "Première version.\n\n"
    if since:
        text += f"Tous les changements : [{since}...v{version}]({repository}/compare/{since}...v{version})\n"
    return text


def repository_url(cwd=ROOT):
    return run("gh", "repo", "view", "--json", "url", "--jq", ".url", cwd=cwd)


def set_version(root, version):
    path = root / "Cargo.toml"
    text, count = VERSION_LINE.subn(rf"\g<1>{version}\g<3>", path.read_text(encoding="utf-8"), count=1)
    assert count == 1
    path.write_text(text, encoding="utf-8")
    # Dans Cargo.lock, seule la version de Cracotte change.
    run("cargo", "update", "--workspace", "--offline", "--quiet", cwd=root)


def add_metainfo_release(text, version, date):
    text = re.sub(rf'\n *<release version="{re.escape(version)}"[^\n]*', "", text)
    return text.replace("<releases>\n", f'<releases>\n    <release version="{version}" date="{date}"/>\n', 1)


@contextlib.contextmanager
def worktree(start):
    with tempfile.TemporaryDirectory(prefix="cracotte-release-") as folder:
        path = Path(folder) / "cracotte"
        run("git", "worktree", "add", "--quiet", "--detach", str(path), start)
        try:
            yield path
        finally:
            run("git", "worktree", "remove", "--force", str(path))


def propose(root, branch, base, title, body, dry_run):
    """Tout dans un commit, la branche envoyée, sa pull request ouverte."""
    run("git", "commit", "--quiet", "--all", "-m", title, cwd=root)
    print(run("git", "show", "--stat", "--format=%s", "HEAD", cwd=root))
    if dry_run:
        print(f"\n--- Pull request {branch} -> {base} (pas faite : --dry-run) ---\n{title}\n\n{body}")
        return
    run("git", "push", "--quiet", "origin", f"HEAD:refs/heads/{branch}", cwd=root)
    print(run("gh", "pr", "create", "--base", base, "--head", branch, "--title", title, "--body", body, cwd=root))


def check(branch=None):
    version = read_version()
    if f"v{version}" in tags():
        sys.exit(f"v{version} est déjà publiée.")
    if branch is not None and branch != f"release/v{version}":
        sys.exit(f"La branche est {branch}, mais la version de Cargo.toml est {version}.")
    if f'<release version="{version}"' not in (ROOT / METAINFO).read_text(encoding="utf-8"):
        sys.exit(f"Pas de ligne <release> pour {version} dans {METAINFO}.")
    print(f"v{version} peut être publiée.", file=sys.stderr)


def notes():
    since = last_tag("HEAD")
    print(changelog(pull_requests("HEAD", since), since, read_version(), repository_url()), end="")


def prepare(version, dry_run):
    run("git", "fetch", "--quiet", "--tags", "origin", "develop", "master")
    since = last_tag("origin/master")
    if since and since != last_tag("origin/develop"):
        sys.exit(f"develop ne contient pas encore {since} : lancer finish et fusionner sa pull request d'abord.")
    pulls = pull_requests("origin/develop", since)
    if since and not pulls:
        sys.exit(f"Aucune pull request fusionnée dans develop depuis {since} : rien à publier.")
    with worktree("origin/develop") as root:
        # Rien à fusionner, sauf après une version dont le paquet a échoué : elle est dans
        # master sans étiquette, et ses numéros seraient en conflit avec les nouveaux.
        run("git", "merge", "--quiet", "--no-edit", "origin/master", cwd=root)
        if version is None:
            labels = set().union(*map(label_names, pulls))
            version = next_version(since and since[1:], read_version(root), labels)
        if since and parse(version) <= parse(since[1:]):
            sys.exit(f"{version} ne vient pas après {since}.")
        set_version(root, version)
        metainfo = root / METAINFO
        date = datetime.date.today().isoformat()
        text = add_metainfo_release(metainfo.read_text(encoding="utf-8"), version, date)
        metainfo.write_text(text, encoding="utf-8")
        body = changelog(pulls, since, version, repository_url())
        # GitHub ferme les issues quand leur pull request atteint la branche par défaut, master.
        body += "".join(f"\nCloses #{n}" for n in closed_issues(pulls))
        propose(root, f"release/v{version}", "master", f"Version {version}", body, dry_run)


def finish(dry_run):
    run("git", "fetch", "--quiet", "--tags", "origin", "develop", "master")
    since = last_tag("origin/master")
    if since is None:
        sys.exit("Aucune version publiée dans master.")
    if since == last_tag("origin/develop"):
        sys.exit(f"develop contient déjà {since}.")
    major, minor, patch = parse(since[1:])
    # La plus petite qui puisse suivre ; prepare la monte s'il y a des nouveautés.
    version = f"{major}.{minor}.{patch + 1}"
    with worktree("origin/master") as root:
        set_version(root, version)
        body = f"Ramène {since} dans develop, dont les constructions sont maintenant `{version}-dev`."
        propose(root, f"release/after-{since}", "develop", f"Reprise du développement après {since}", body, dry_run)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("version")
    commands.add_parser("check").add_argument("--branch")
    commands.add_parser("notes")
    p = commands.add_parser("prepare")
    p.add_argument("version", nargs="?")
    p.add_argument("--dry-run", action="store_true")
    commands.add_parser("finish").add_argument("--dry-run", action="store_true")
    args = parser.parse_args()
    match args.command:
        case "version":
            print(read_version())
        case "check":
            check(args.branch)
        case "notes":
            notes()
        case "prepare":
            prepare(args.version, args.dry_run)
        case "finish":
            finish(args.dry_run)


if __name__ == "__main__":
    main()
