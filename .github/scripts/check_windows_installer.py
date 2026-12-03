"""Install and start the packaged application on a clean Windows CI runner."""

from contextlib import closing
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import time


def check_first_run(app, database, migrations):
    with subprocess.Popen([str(app)], cwd=app.parent) as process:
        try:
            deadline = time.monotonic() + 90
            while not database.is_file():
                if process.poll() is not None:
                    raise RuntimeError(
                        f"Aplikacja zakończyła pracę z kodem {process.returncode} przed otwarciem kartoteki."
                    )
                if time.monotonic() >= deadline:
                    raise TimeoutError("Zainstalowana aplikacja nie utworzyła bazy przy pierwszym uruchomieniu.")
                time.sleep(0.5)

            # The application renames the working database only after all migrations succeed.
            uri = database.as_uri() + "?mode=ro"
            with closing(sqlite3.connect(uri, uri=True)) as connection:
                rows = connection.execute("SELECT version FROM __diesel_schema_migrations ORDER BY version")
                applied = [version for (version,) in rows]
                if applied != migrations:
                    raise RuntimeError(f"Niezgodny schemat zainstalowanej aplikacji. Zapisane migracje: {applied}")
                if connection.execute("PRAGMA quick_check").fetchall() != [("ok",)]:
                    raise RuntimeError("Kontrola spójności nowej bazy zakończyła się błędem.")
            if process.poll() is not None:
                raise RuntimeError(f"Aplikacja zakończyła pracę podczas otwierania kartoteki (kod {process.returncode}).")
        finally:
            if process.poll() is None:
                process.kill()


def main():
    if os.name != "nt" or os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
        raise SystemExit("Ten test jest przeznaczony dla czystej maszyny Windows w GitHub Actions.")

    tauri = Path("src-tauri")
    config = json.loads((tauri / "tauri.conf.json").read_text(encoding="utf-8"))
    local = Path(os.environ["LOCALAPPDATA"])
    app = local / config["productName"] / "ewidencja-schroniska.exe"
    database = local / config["identifier"] / "ewidencja.sqlite3"
    if app.parent.exists() or database.parent.exists():
        raise RuntimeError("Test instalacji wymaga pustego profilu aplikacji.")

    installers = list((tauri / "target/release/bundle/nsis").glob("*-setup.exe"))
    if len(installers) != 1:
        raise RuntimeError(f"Oczekiwano jednego instalatora NSIS, znaleziono {len(installers)}.")
    subprocess.run([str(installers[0].resolve()), "/S"], check=True, timeout=600)
    if not app.is_file():
        raise RuntimeError(f"Instalator nie utworzył pliku {app.name} w katalogu aplikacji.")

    scripts = (tauri / "migrations").glob("*/up.sql")
    migrations = sorted(script.parent.name.split("_", 1)[0] for script in scripts)
    check_first_run(app, database, migrations)
    print(f"Sprawdzono instalację, uruchomienie i {len(migrations)} migracji SQLite.")


if __name__ == "__main__":
    main()
