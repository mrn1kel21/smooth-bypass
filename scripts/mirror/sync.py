"""Mirror only stable Smooth U release assets. Never execute downloaded files."""
import base64
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE / "data"
PUBLIC = ROOT / "public"
REPO = "Walifun/Smooth-U"
EXE = "Smooth-U.exe"
ZIP = "Smooth-U-x64.zip"
LIMIT = 64 << 20


def require(condition, error):
    if not condition:
        raise ValueError(error)


def get(url, dest, limit):
    subprocess.run(["curl", "-q", "-fsSL", "--proto", "=https", "--proto-redir", "=https",
                    "--connect-timeout", "10", "--max-time", "100", "--retry", "2",
                    "--max-filesize", str(limit), "-A", "Smooth-U-mirror", "-o", str(dest), url], check=True)
    require(0 < dest.stat().st_size <= limit, "Size limit")
    return dest.read_bytes()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def version(tag):
    require(re.fullmatch(r"v\d{1,9}\.\d{1,9}\.\d{1,9}", tag, re.ASCII), "Invalid version")
    return tuple(map(int, tag[1:].split(".")))


def integer(raw):
    raw = raw.lstrip(b"\0") or b"\0"
    if raw[0] >= 128:
        raw = b"\0" + raw
    return bytes([2, len(raw)]) + raw


def verify(raw, tmp):
    obj = json.loads(raw)
    payload = obj["payload"].encode("utf-8")
    sig = bytes.fromhex(obj["signature"])
    require(len(sig) == 64, "Invalid signature length")
    # Convert P1363 into the ASN.1 format used by OpenSSL.
    pair = integer(sig[:32]) + integer(sig[32:])
    (tmp / "signature").write_bytes(bytes([48, len(pair)]) + pair)
    pub = bytes.fromhex((HERE / "update-key.hex").read_text())
    spki = bytes.fromhex("3059301306072a8648ce3d020106082a8648ce3d03010703420004") + pub
    (tmp / "key.pem").write_bytes(b"-----BEGIN PUBLIC KEY-----\n" +
                                    base64.encodebytes(spki) + b"-----END PUBLIC KEY-----\n")
    subprocess.run(["openssl", "dgst", "-sha256", "-verify", str(tmp / "key.pem"),
                    "-signature", str(tmp / "signature")], input=payload, check=True, stdout=subprocess.PIPE)
    data = json.loads(payload)
    require(data["repo"] == REPO and 0 < data["size"] <= LIMIT, "Invalid manifest")
    version(data["tag"])
    return data


def sync(tmp):
    release = json.loads(get("https://api.github.com/repos/" + REPO + "/releases/latest", tmp / "release", 2 << 20))
    tag = release["tag_name"]
    number = version(tag)
    require(not release["draft"] and not release["prerelease"], "Stable releases only")
    assets = {a["name"]: a for a in release["assets"] if a["state"] == "uploaded"}
    current = PUBLIC / "latest.json"
    folder = PUBLIC / tag
    if current.exists():
        previous = verify(current.read_bytes(), tmp)
        require(number >= version(previous["tag"]), "Refusing rollback")
    else:
        previous = None

    def matches(name, body):
        a = assets[name]
        return len(body) == a["size"] and "sha256:" + sha(body) == a["digest"]

    def asset(name, limit):
        require(0 < assets[name]["size"] <= limit, "Invalid GitHub asset size")
        url = "https://github.com/" + REPO + "/releases/download/" + tag + "/" + name
        body = get(url, tmp / name, limit)
        require(matches(name, body), "GitHub digest mismatch: " + name)
        return body

    if previous and previous["tag"] == tag and all((folder / n).is_file() and matches(n, (folder / n).read_bytes()) for n in (EXE, ZIP)):
        require("sha256:" + previous["sha256"] == assets[EXE]["digest"], "Unexpected replacement")
        print("Already synchronized", tag)
        return

    manifest = (HERE / "v0.6.3.json").read_bytes() if tag == "v0.6.3" else asset("update.json", 1 << 20)
    data = verify(manifest, tmp)
    require(data["tag"] == tag, "Version mismatch")
    if previous and previous["tag"] == tag:
        require(previous["sha256"] == data["sha256"], "Use a new version for replacement binaries")
    exe = asset(EXE, LIMIT)
    require(len(exe) == data["size"] and sha(exe) == data["sha256"], "Signed digest mismatch")
    asset(ZIP, LIMIT)
    with zipfile.ZipFile(tmp / ZIP) as z:
        require(z.namelist() == ["Smooth U/Smooth U.exe"] and z.infolist()[0].file_size == len(exe), "Unexpected ZIP")
        require(z.read(z.infolist()[0]) == exe, "ZIP mismatch")

    folder.mkdir(exist_ok=True)
    for name in (EXE, ZIP):
        (tmp / name).chmod(0o644)
        os.replace(tmp / name, folder / name)
    (tmp / "ready").write_bytes(manifest)
    (tmp / "ready").chmod(0o644)
    os.replace(tmp / "ready", current)
    print("Published", tag)


if __name__ == "__main__":
    os.umask(0o022)
    PUBLIC.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=ROOT) as work:
        sync(Path(work))
