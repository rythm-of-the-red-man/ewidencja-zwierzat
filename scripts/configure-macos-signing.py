#!/usr/bin/env python3
"""Zapisz dane do podpisywania macOS w chronionym środowisku GitHub Actions."""
import argparse
import base64
import getpass
import json
from pathlib import Path
import re
import subprocess
import sys

REPO = "rythm-of-the-red-man/ewidencja-zwierzat"
ENV = "macos-signing"
API = f"repos/{REPO}/environments/{ENV}"
OPENSSL = "/usr/bin/openssl"


def github(*args, data=None):
    return subprocess.run(
        ["gh", *args], input=data, stdout=subprocess.PIPE, check=True
    ).stdout


def check_environment():
    policy = json.loads(github("api", API))["deployment_branch_policy"]
    rules = json.loads(github("api", API + "/deployment-branch-policies"))
    allowed = {("branch", "main"), ("tag", "v*.*.*")}
    if (
        not policy
        or not policy["custom_branch_policies"]
        or rules["total_count"] != len(allowed)
        or {(r["type"], r["name"]) for r in rules["branch_policies"]} != allowed
    ):
        sys.exit("Sprawdź ograniczenia gałęzi i tagów środowiska macos-signing.")


def read_identity(path, password):
    if path.suffix.lower() != ".p12" or not path.is_file() or not password:
        sys.exit("Wybierz plik .p12 zabezpieczony hasłem.")
    cert = path.read_bytes()
    encoded = base64.b64encode(cert)
    if len(encoded) > 48 * 1024:
        sys.exit("Plik jest za duży. Wyeksportuj wyłącznie jedną tożsamość.")
    # Inspect only public certificates and bag metadata. Never extract a private key.
    result = subprocess.run(
        [OPENSSL, "pkcs12", "-clcerts", "-nokeys", "-info", "-passin", "stdin",
         "-in", str(path)],
        input=password + b"\n", capture_output=True,
    )
    if result.returncode:
        sys.exit("Nie można otworzyć pliku P12. Sprawdź format i hasło eksportu.")
    if b"keybag" not in result.stderr.lower() or result.stdout.count(b"BEGIN CERTIFICATE") != 1:
        sys.exit("Wyeksportuj jeden certyfikat wraz z jego kluczem prywatnym.")
    info = subprocess.run(
        [OPENSSL, "x509", "-noout", "-subject", "-checkend", "0"],
        input=result.stdout, capture_output=True,
    )
    if info.returncode or b"Developer ID Application:" not in info.stdout:
        sys.exit("Wymagany jest ważny certyfikat Developer ID Application.")
    return encoded


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("certificate", type=Path, help="Plik .p12 poza repozytorium")
    args = parser.parse_args()
    if not sys.stdin.isatty():
        sys.exit("Uruchom skrypt w interaktywnym Terminalu na Macu.")
    path = args.certificate.expanduser().resolve()
    if Path(__file__).resolve().parents[1] in path.parents:
        sys.exit("Przenieś plik P12 poza repozytorium.")
    check_environment()
    print(f"Cel na GitHubie: {REPO} → {ENV}")
    password = getpass.getpass("Hasło eksportu .p12: ").encode()
    cert = read_identity(path, password)
    account = input("E-mail konta Apple Developer: ").strip()
    token = getpass.getpass("Hasło aplikacji z account.apple.com: ").strip()
    if "@" not in account or not re.fullmatch(r"[A-Za-z0-9]{4}(-[A-Za-z0-9]{4}){3}", token):
        sys.exit("Podaj e-mail i osobne hasło aplikacji w formacie xxxx-xxxx-xxxx-xxxx.")
    if input("Zapisać lub zastąpić cztery sekrety w tym środowisku? [tak/N] ").strip() != "tak":
        sys.exit("Anulowano. Żaden sekret nie został wysłany.")
    secrets = {
        "APPLE_CERTIFICATE": cert,
        "APPLE_CERTIFICATE_PASSWORD": password,
        "APPLE_ID": account.encode(),
        "APPLE_PASSWORD": token.encode(),
    }
    for name, value in secrets.items():
        github("secret", "set", name, "--repo", REPO, "--env", ENV, data=value)
        print(f"Zapisano {name}")
    names = json.loads(github("secret", "list", "--repo", REPO, "--env", ENV, "--json", "name"))
    if not secrets.keys() <= {item["name"] for item in names}:
        sys.exit("Nie udało się potwierdzić wszystkich nazw sekretów. Sprawdź środowisko na GitHubie.")
    print("Gotowe. Uruchom próbę podpisywania na main w GitHub Actions.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, subprocess.CalledProcessError):
        sys.exit("Błąd odczytu lub GitHub CLI. Sprawdź plik i uprawnienia gh, a następnie ponów konfigurację.")
