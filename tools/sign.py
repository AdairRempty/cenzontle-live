#!/usr/bin/env python3
"""Signs a release, so that the app can install it by itself. Only whoever keeps the key can.

  python tools/sign.py --new-key    once: makes the key, and shows its public half, which goes in KEY of src/updates.rs
  python tools/sign.py 1.1.0        before publishing: signs the SHA256SUMS.txt of that release, which you have to download from its
                                    draft, and leaves SHA256SUMS.sig here, to add to its files. Then it can be published

The key stays in ~/Documents/cenzontle-live-signing-key.pem, locked with a password, and must never reach GitHub: it is what
protects everyone who has the app if someone gets into the account. Needs OpenSSL 3 or later, which comes with Git for Windows.
"""
import getpass, os, shutil, subprocess, sys
from pathlib import Path

REPOSITORY = "https://github.com/AdairRempty/cenzontle-live"
KEY = Path.home() / "Documents/cenzontle-live-signing-key.pem"
DOWNLOADS = Path.home() / "Downloads"
GIT = Path(os.environ.get("ProgramFiles", "C:/Program Files")) / "Git"


def openssl(*arguments, password=None, data=None):
    candidates = [shutil.which("openssl"), GIT / "mingw64/bin/openssl.exe", GIT / "ucrt64/bin/openssl.exe", GIT / "usr/bin/openssl.exe"]
    program = next((c for c in candidates if c and Path(c).exists()), None)
    if not program:
        raise SystemExit("OpenSSL is missing. It comes with Git for Windows.")
    # In a variable of that process only: other programs could see it among the arguments.
    environment = dict(os.environ, SIGNING_PASSWORD=password or "")
    r = subprocess.run([str(program), *map(str, arguments)], input=data, capture_output=True, env=environment)
    if r.returncode:
        raise SystemExit(f"OpenSSL failed. Is the password right?\n{r.stderr.decode(errors='replace')}")
    return r.stdout


def new_key(path, password):
    """Returns its public half."""
    # It only touches the disk already locked. With scrypt, trying passwords one by one is slow for whoever steals the file.
    bare = openssl("genpkey", "-algorithm", "ed25519")
    openssl("pkcs8", "-topk8", "-scrypt", "-v2", "aes-256-cbc", "-passout", "env:SIGNING_PASSWORD", "-out", path, password=password, data=bare)
    Path(path).chmod(0o600)
    return public(path, password)


def public(path, password):
    # The key itself is the last 32 bytes; before it goes only which kind it is.
    return openssl("pkey", "-in", path, "-passin", "env:SIGNING_PASSWORD", "-pubout", "-outform", "DER", password=password)[-32:].hex()


def sign(sums, path, password, signature):
    """`sums`: the file with the hashes."""
    openssl("pkeyutl", "-sign", "-rawin", "-in", sums, "-inkey", path, "-passin", "env:SIGNING_PASSWORD", "-out", signature, password=password)
    if Path(signature).stat().st_size != 64:
        raise SystemExit("That signature is not valid: OpenSSL 3 or later is needed.")


def find_sums(version, *folders):
    """The newest list of hashes of that version. The browser may have saved it as “SHA256SUMS (1).txt”."""
    # The version goes in what is signed: with the list of another one, the app would not accept it.
    first = f"# cenzontle-live {version}".encode()
    lists = [f for folder in folders for f in Path(folder).glob("SHA256SUMS*.txt") if f.read_bytes().splitlines()[:1] == [first]]
    return max(lists, key=lambda f: f.stat().st_mtime, default=None)


def main():
    if len(sys.argv) != 2 or sys.argv[1] in ("-h", "--help"):
        raise SystemExit(__doc__)
    if sys.argv[1] == "--new-key":
        if KEY.exists():
            raise SystemExit(f"There is already a key in {KEY}. With another one, the copies already installed could not update by themselves.")
        password = getpass.getpass("New password for the key: ")
        if len(password) < 12 or password != getpass.getpass("Again: "):
            raise SystemExit("It must have at least 12 characters, and be the same both times.")
        KEY.parent.mkdir(exist_ok=True)
        half = new_key(KEY, password)
        print(f"\nThe key is in {KEY}. Keep a copy of it and of its password outside this computer.\n\nPublic half, which anyone can see:\n{half}")
        return
    version = sys.argv[1].removeprefix("v")
    sums = find_sums(version, DOWNLOADS, ".")
    if not sums:
        raise SystemExit(f"Download SHA256SUMS.txt from the draft of {version} first, and leave it in {DOWNLOADS}:\n{REPOSITORY}/releases")
    if not KEY.exists():
        raise SystemExit(f"The key is not in {KEY}. If it is on a USB stick, copy it there and run this again. It must keep its name.")
    print(f"{sums}\n\n{sums.read_text()}")
    sign(sums, KEY, getpass.getpass("Password of the key: "), "SHA256SUMS.sig")
    print(f"\nReady: {Path('SHA256SUMS.sig').resolve()}\nAdd it to the files of the draft, and then publish it: {REPOSITORY}/releases")


if __name__ == "__main__":
    main()
