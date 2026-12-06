#!/usr/bin/env python3
"""Upload ClipVid workspace ke GitHub dalam SATU commit (Git Data API).

Dipakai karena github_pat.py upload = 1 file = 1 commit; 154 file akan
membanjiri history main dengan 154 commit. Skrip ini memakai mekanisme
kredensial yang SAMA PERSIS dengan github_pat.py (surrogate exchange,
connection custom.github-pat, hanya api.github.com; token tidak pernah
dicetak / ditulis ke log).

Cara pakai:
  python3 work/upload_workspace_github.py /tmp/upload_list.txt
  (daftar file: satu path repo per baris, relatif ke super-engine-rust)

Langkah: baca HEAD main -> buat blob per file -> buat tree (base_tree =
tree HEAD) -> buat commit -> update ref main. Verifikasi di akhir.
"""
import base64
import json
import sys
import urllib.error
import urllib.request

sys.path.insert(0, "/opt/muse/skills/custom-connector-setup/bin")
from dynamic_credentials import add_surrogate_to_request, read_json_response

API = "https://api.github.com"
OWNER = "DavidTimoteus"
REPO = "ClipVid"
CONNECTION = "custom.github-pat"
HOSTS = ["api.github.com"]
ROOT = "/home/hatch/workspace/motion-klip/super-engine-rust"


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        raise RuntimeError("redirect refused, verify the endpoint")


def call(method, path, payload=None):
    url = API + path
    data = json.dumps(payload).encode() if payload is not None else None
    req = urllib.request.Request(url, data=data, method=method)
    req.add_header("Accept", "application/vnd.github+json")
    req.add_header("X-GitHub-Api-Version", "2022-11-28")
    if data is not None:
        req.add_header("Content-Type", "application/json")
    add_surrogate_to_request(req, CONNECTION, allowed_hosts=HOSTS)
    try:
        with urllib.request.build_opener(NoRedirect()).open(req, timeout=120) as resp:
            return resp.status, read_json_response(resp)
    except urllib.error.HTTPError as e:
        try:
            body = e.read().decode()
        except Exception:
            body = ""
        return e.code, {"error": body[:2000]}


def main():
    list_path = sys.argv[1]
    with open(list_path) as f:
        paths = [line.strip() for line in f if line.strip()]
    print(f"files: {len(paths)}")

    # 1. HEAD main
    status, ref = call("GET", f"/repos/{OWNER}/{REPO}/git/ref/heads/main")
    assert status == 200, f"get ref failed: {status} {ref}"
    head_sha = ref["object"]["sha"]
    print(f"HEAD main sebelum: {head_sha}")
    status, commit = call("GET", f"/repos/{OWNER}/{REPO}/git/commits/{head_sha}")
    assert status == 200, f"get commit failed: {status} {commit}"
    base_tree = commit["tree"]["sha"]

    # 2. Blobs
    tree_entries = []
    for i, p in enumerate(paths, 1):
        with open(f"{ROOT}/{p}", "rb") as f:
            content = base64.b64encode(f.read()).decode()
        status, blob = call("POST", f"/repos/{OWNER}/{REPO}/git/blobs",
                            {"content": content, "encoding": "base64"})
        assert status == 201, f"blob {p} failed: {status} {blob}"
        tree_entries.append({"path": p, "mode": "100644",
                             "type": "blob", "sha": blob["sha"]})
        if i % 25 == 0 or i == len(paths):
            print(f"  blobs {i}/{len(paths)}")

    # 3. Tree
    status, tree = call("POST", f"/repos/{OWNER}/{REPO}/git/trees",
                        {"base_tree": base_tree, "tree": tree_entries})
    assert status == 201, f"tree failed: {status} {tree}"
    print(f"tree: {tree['sha']}")

    # 4. Commit (pesan dari argv[2] bila diberikan — file teks; default: P1)
    if len(sys.argv) > 2:
        with open(sys.argv[2]) as f:
            msg = f.read()
    else:
        msg = ("P1: migrasi workspace Cargo (audit §4.3) + paritas frame/gates\n\n"
           "- Workspace satu Cargo: crates/clipvid-spec, clipvid, "
           "clipvid-gates, clipvid-thumbnail, clipvid-cli\n"
           "- fframes fork rev 8a151fc9 (Fix A ceiling limiter -4.5 dBFS), "
           "ffmpeg-sys-fframes fork branch fframes\n"
           "- Paritas vs produksi fase5e: Nyolong 1014/1014 frame "
           "pixel-identical, Nenek 1458/1458 frame pixel-identical, "
           "gates 11/11 PASS kedua klip (lihat work/parity/FRAME_PARITY.md)\n"
           "- Audio beda hanya sebagai konsekuensi Fix A (mean loudness "
           "identik; Nenek max -4.5 dB = ceiling baru)\n"
           "- cargo test: 135 passed + 1 ignored, 0 failed")
    status, new_commit = call("POST", f"/repos/{OWNER}/{REPO}/git/commits",
                              {"message": msg, "tree": tree["sha"],
                               "parents": [head_sha]})
    assert status == 201, f"commit failed: {status} {new_commit}"
    print(f"commit baru: {new_commit['sha']}")

    # 5. Update ref main
    status, upd = call("PATCH", f"/repos/{OWNER}/{REPO}/git/refs/heads/main",
                       {"sha": new_commit["sha"]})
    assert status == 200, f"update ref failed: {status} {upd}"
    print(f"main -> {new_commit['sha']}")

    # 6. Verifikasi
    status, ref2 = call("GET", f"/repos/{OWNER}/{REPO}/git/ref/heads/main")
    assert status == 200 and ref2["object"]["sha"] == new_commit["sha"], \
        f"verifikasi ref gagal: {status} {ref2}"
    print("VERIFIKASI OK: HEAD main = commit baru")
    print(f"https://github.com/{OWNER}/{REPO}/commit/{new_commit['sha']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
