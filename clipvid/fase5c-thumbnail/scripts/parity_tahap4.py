#!/usr/bin/env python3
"""Parity pipeline GFPGAN Tahap 4: torch vs ONNX/ORT, per wajah.

Fase 5c Tahap 4 (ClipVid). Pipeline LENGKAP yang sama di kedua jalur, hanya
backend model yang berbeda (torch .pth vs ONNX via ORT):
    RetinaFace detect -> align 512 -> GFPGAN forward (fixed-noise) ->
    ParseNet mask -> paste-back (mask ParseNet, upscale_factor=2,
    background LANCZOS4 — bg_upsampler=None, sama di kedua jalur).

Referensi torch = GERBANG (bukan run default acak): GFPGAN dipanggil
langsung dengan randomize_noise=False (enhance() TIDAK mengekspos flag itu).

Glue (numpy/cv2) IDENTIK di kedua jalur — disalin dari kode asli:
- deteksi: facexlib RetinaFace.detect_faces (transform + decode + NMS);
  forward mentah saja yang diganti ORT pada mode onnx.
- align: cv2.estimateAffinePartial2D (LMEDS) + warpAffine, template 5 titik
  FaceRestoreHelper, borderValue (135,133,132).
- GFPGAN pre/post: basicsr img2tensor/tensor2img + normalize 0.5
  (persis GFPGANer.enhance).
- ParseNet + paste: FaceRestoreHelper.paste_faces_to_input_image
  (use_parse=True): argmax -> colormap -> GaussianBlur 2x (101,101,11) ->
  potong tepi 10px -> /255 -> warp balik; extra_offset 0.5*upscale.

Mode:
    torch   : backend torch (.pth), tulis work/tahap4/torch/<tag>.*
    onnx    : backend ORT (models/*.onnx), tulis work/tahap4/onnx/<tag>.*
    compare : baca kedua direktori, tulis work/tahap4/<tag>.parity.json
              + work/tahap4/parity_summary.json
Tiap mode = 1 proses (peak RSS per proses bermakna). Tiap stage forward
dijalankan 2x per wajah (waktu run1 + run2 dicatat).

Penggunaan:
    ~/workspace/motion-klip/upscaler-venv/bin/python scripts/parity_tahap4.py torch
    ~/workspace/motion-klip/upscaler-venv/bin/python scripts/parity_tahap4.py onnx
    ~/workspace/motion-klip/upscaler-venv/bin/python scripts/parity_tahap4.py compare
"""
import argparse
import hashlib
import json
import os
import resource
import shutil
import sys
import time

import cv2
import numpy as np
import torch

BASE = os.path.expanduser(
    "~/workspace/motion-klip/super-engine-rust/fase5c-thumbnail")
WORK = os.path.join(BASE, "work", "tahap4")
MODELS = os.path.join(BASE, "models")
VENV = os.path.expanduser("~/workspace/motion-klip/upscaler-venv")

FACES = {
    "kartu": os.path.expanduser(
        "~/workspace/motion-klip/kartu-rahasia/out/thumb_work/face_crop_raw.png"),
    "cilukba": os.path.expanduser(
        "~/workspace/motion-klip/cilukba-brankas/out/thumb_work/webcam_cand_701.5.png"),
    "prinsip": os.path.expanduser(
        "~/workspace/motion-klip/prinsip-lelaki/out/thumb_work/face_crop_raw.png"),
}

# Template 5 titik standar FFHQ 512 (FaceRestoreHelper, template_3points=False)
FACE_TEMPLATE = np.array([
    [192.98138, 239.94708], [318.90277, 240.1936], [256.63416, 314.01935],
    [201.26117, 371.41043], [313.08905, 371.15118]], dtype=np.float32)

MASK_COLORMAP = [0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
                 255, 255, 0, 255, 0, 0, 0]
UPSCALE = 2


def md5(path):
    h = hashlib.md5()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


# ---------------------------------------------------------------- backend
class TorchBackend:
    """Tiga model torch dari .pth resmi."""

    def __init__(self):
        from copy import deepcopy
        from gfpgan.archs.gfpganv1_clean_arch import GFPGANv1Clean
        from facexlib.detection.retinaface import RetinaFace
        from facexlib.parsing.parsenet import ParseNet
        self.times = {}
        t0 = time.time()
        ck = torch.load(os.path.join(VENV, "models/GFPGANv1.4.pth"),
                        map_location="cpu", weights_only=True)["params_ema"]
        self.gfpgan = GFPGANv1Clean(
            out_size=512, num_style_feat=512, channel_multiplier=2,
            decoder_load_path=None, fix_decoder=False, num_mlp=8,
            input_is_latent=True, different_w=True, narrow=1, sft_half=True)
        self.gfpgan.load_state_dict(ck, strict=True)
        self.gfpgan.eval()
        self.times["load_gfpgan_s"] = round(time.time() - t0, 3)

        t0 = time.time()
        sd = torch.load(os.path.join(
            VENV, "work/gfpgan/weights/detection_Resnet50_Final.pth"),
            map_location="cpu", weights_only=True)
        for k, v in deepcopy(sd).items():
            if k.startswith("module."):
                sd[k[7:]] = v
                sd.pop(k)
        self.retina = RetinaFace(network_name="resnet50", half=False,
                                 device=torch.device("cpu"))
        self.retina.load_state_dict(sd, strict=True)
        self.retina.eval()
        self.times["load_retinaface_s"] = round(time.time() - t0, 3)

        t0 = time.time()
        self.parse = ParseNet(in_size=512, out_size=512, parsing_ch=19)
        self.parse.load_state_dict(torch.load(os.path.join(
            VENV, "work/gfpgan/weights/parsing_parsenet.pth"),
            map_location="cpu", weights_only=True), strict=True)
        self.parse.eval()
        self.times["load_parsenet_s"] = round(time.time() - t0, 3)

    def retina_forward(self, x):
        with torch.no_grad():
            return self.retina(x)

    def gfpgan_forward(self, x):
        with torch.no_grad():
            return self.gfpgan(x, return_rgb=False,
                               randomize_noise=False)[0]

    def parse_forward(self, x):
        with torch.no_grad():
            return self.parse(x)[0]


class OrtBackend:
    """Tiga model ONNX via onnxruntime 1.32.0."""

    def __init__(self):
        import onnxruntime as ort
        self.times = {}
        so = ort.SessionOptions()
        so.intra_op_num_threads = 2
        so.inter_op_num_threads = 1
        t0 = time.time()
        self.s_gfpgan = ort.InferenceSession(
            os.path.join(MODELS, "GFPGANv1.4.onnx"),
            sess_options=so, providers=["CPUExecutionProvider"])
        self.times["load_gfpgan_s"] = round(time.time() - t0, 3)
        t0 = time.time()
        self.s_retina = ort.InferenceSession(
            os.path.join(MODELS, "retinaface_resnet50.onnx"),
            sess_options=so, providers=["CPUExecutionProvider"])
        self.times["load_retinaface_s"] = round(time.time() - t0, 3)
        t0 = time.time()
        self.s_parse = ort.InferenceSession(
            os.path.join(MODELS, "parsenet.onnx"),
            sess_options=so, providers=["CPUExecutionProvider"])
        self.times["load_parsenet_s"] = round(time.time() - t0, 3)

    def retina_forward(self, x):
        loc, conf, ldm = self.s_retina.run(
            None, {"input": x.numpy()})
        return (torch.from_numpy(loc), torch.from_numpy(conf),
                torch.from_numpy(ldm))

    def gfpgan_forward(self, x):
        out = self.s_gfpgan.run(None, {"input": x.numpy()})[0]
        return torch.from_numpy(out)

    def parse_forward(self, x):
        out = self.s_parse.run(None, {"input": x.numpy()})[0]
        return torch.from_numpy(out)


# ---------------------------------------------------------------- pipeline
def detect_faces(img_bgr, backend):
    """Replikasi persis RetinaFace.detect_faces (use_origin_size=True,
    conf 0.97, nms 0.4). Mengembalikan array [N, 15]: box(4)+score+landmark(10).
    """
    from facexlib.detection.retinaface import generate_config
    from facexlib.detection.retinaface_utils import (
        PriorBox, decode, decode_landm, py_cpu_nms)
    cfg = generate_config("resnet50")
    mean = torch.tensor([[[[104.]], [[117.]], [[123.]]]])
    image = img_bgr.astype(np.float32)
    image = image.transpose(2, 0, 1)
    image = torch.from_numpy(image).unsqueeze(0)
    image = image - mean
    loc, conf, landmarks = backend.retina_forward(image)
    h, w = img_bgr.shape[0:2]
    scale = torch.tensor([w, h, w, h], dtype=torch.float32)
    scale1 = torch.tensor([w, h] * 5, dtype=torch.float32)
    priorbox = PriorBox(cfg, image_size=image.shape[2:])
    priors = priorbox.forward()
    boxes = decode(loc.data.squeeze(0), priors.data, cfg["variance"])
    boxes = boxes * scale
    boxes = boxes.cpu().numpy()
    scores = conf.squeeze(0).data.cpu().numpy()[:, 1]
    landmarks = decode_landm(landmarks.squeeze(0), priors, cfg["variance"])
    landmarks = landmarks * scale1
    landmarks = landmarks.cpu().numpy()
    inds = np.where(scores > 0.97)[0]
    boxes, landmarks, scores = boxes[inds], landmarks[inds], scores[inds]
    order = scores.argsort()[::-1]
    boxes, landmarks, scores = boxes[order], landmarks[order], scores[order]
    bb = np.hstack((boxes, scores[:, np.newaxis])).astype(np.float32, copy=False)
    keep = py_cpu_nms(bb, 0.4)
    bb, landmarks = bb[keep, :], landmarks[keep]
    return np.concatenate((bb, landmarks), axis=1)


def align_face(img_bgr, landmark5):
    """estimateAffinePartial2D (LMEDS) + warpAffine ke 512x512."""
    affine = cv2.estimateAffinePartial2D(
        landmark5.astype(np.float32), FACE_TEMPLATE, method=cv2.LMEDS)[0]
    cropped = cv2.warpAffine(img_bgr, affine, (512, 512),
                             borderMode=cv2.BORDER_CONSTANT,
                             borderValue=(135, 133, 132))
    return affine, cropped


def restore_face(cropped_bgr, backend):
    """GFPGAN forward fixed-noise; kembalikan restored uint8 BGR + float [-1,1]."""
    from basicsr.utils import img2tensor, tensor2img
    from torchvision.transforms.functional import normalize
    t = img2tensor(cropped_bgr / 255., bgr2rgb=True, float32=True)
    normalize(t, (0.5, 0.5, 0.5), (0.5, 0.5, 0.5), inplace=True)
    t = t.unsqueeze(0)
    out = backend.gfpgan_forward(t)
    restored = tensor2img(out.squeeze(0), rgb2bgr=True, min_max=(-1, 1))
    return restored.astype("uint8"), out.squeeze(0).numpy()


def parse_soft_mask(restored_bgr, backend):
    """ParseNet -> argmax -> colormap -> blur 2x -> potong tepi -> /255.
    Mengembalikan (argmax uint8 [512,512], soft mask float32 [512,512])."""
    from basicsr.utils import img2tensor
    from torchvision.transforms.functional import normalize
    face_input = cv2.resize(restored_bgr, (512, 512),
                            interpolation=cv2.INTER_LINEAR)
    t = img2tensor(face_input.astype("float32") / 255., bgr2rgb=True,
                   float32=True)
    normalize(t, (0.5, 0.5, 0.5), (0.5, 0.5, 0.5), inplace=True)
    t = torch.unsqueeze(t, 0)
    logits = backend.parse_forward(t)
    argmax = logits.argmax(dim=1).squeeze().cpu().numpy().astype(np.uint8)
    mask = np.zeros(argmax.shape, dtype=np.float32)
    for idx, color in enumerate(MASK_COLORMAP):
        mask[argmax == idx] = color
    mask = cv2.GaussianBlur(mask, (101, 101), 11)
    mask = cv2.GaussianBlur(mask, (101, 101), 11)
    th = 10
    mask[:th, :] = 0
    mask[-th:, :] = 0
    mask[:, :th] = 0
    mask[:, -th:] = 0
    mask = mask / 255.
    return argmax, mask, logits.squeeze(0).numpy()


def paste_back(img_bgr, restored_bgr, soft_mask, affine):
    """Replikasi paste_faces_to_input_image (use_parse=True, upscale=2,
    bg = resize LANCZOS4)."""
    h, w, _ = img_bgr.shape
    h_up, w_up = int(h * UPSCALE), int(w * UPSCALE)
    bg = cv2.resize(img_bgr, (w_up, h_up), interpolation=cv2.INTER_LANCZOS4)
    inv = cv2.invertAffineTransform(affine)
    inv = inv * UPSCALE
    inv[:, 2] += 0.5 * UPSCALE
    inv_restored = cv2.warpAffine(restored_bgr, inv, (w_up, h_up))
    m = cv2.resize(soft_mask, restored_bgr.shape[:2][::-1])
    m = cv2.warpAffine(m, inv, (w_up, h_up), flags=3)
    inv_soft = m[:, :, None]
    pasted = inv_soft * inv_restored + (1 - inv_soft) * bg
    return pasted.astype(np.uint8), pasted


def run_pipeline(tag, img_path, backend, outdir):
    img = cv2.imread(img_path)
    assert img is not None, f"tidak bisa baca {img_path}"
    meta = {"tag": tag, "input": img_path, "input_md5": md5(img_path),
            "input_shape_hw": [int(img.shape[0]), int(img.shape[1])]}
    t_stage = {}

    # 1. deteksi (2 run: run1 = output tersimpan, run2 = waktu saja)
    t = []
    for _ in range(2):
        t0 = time.time()
        det = detect_faces(img, backend)
        t.append(round(time.time() - t0, 3))
    t_stage["retinaface_s"] = t
    assert len(det) >= 1, f"{tag}: RetinaFace tidak menemukan wajah!"
    meta["n_faces"] = int(len(det))
    # pakai wajah pertama (skor tertinggi, sesudah sort+NMS)
    box = det[0]
    landmark5 = np.array([[box[i], box[i + 1]] for i in range(5, 15, 2)],
                         dtype=np.float32)
    meta["det_box_xyxy"] = [round(float(v), 3) for v in box[0:4]]
    meta["det_score"] = round(float(box[4]), 6)
    meta["det_landmarks_5"] = [[round(float(x), 3), round(float(y), 3)]
                               for x, y in landmark5]
    np.save(os.path.join(outdir, f"{tag}.det.npy"), det)

    # 2. align (deterministik; 1 run)
    t0 = time.time()
    affine, cropped = align_face(img, landmark5)
    t_stage["align_s"] = [round(time.time() - t0, 3)]
    cv2.imwrite(os.path.join(outdir, f"{tag}.aligned_512.png"), cropped)
    meta["aligned_512_md5"] = md5(os.path.join(outdir, f"{tag}.aligned_512.png"))
    meta["affine"] = [[round(float(v), 6) for v in row] for row in affine]

    # 3. GFPGAN (2 run)
    t = []
    for i in range(2):
        t0 = time.time()
        restored, restored_f = restore_face(cropped, backend)
        t.append(round(time.time() - t0, 3))
        if i == 0:
            cv2.imwrite(os.path.join(outdir, f"{tag}.restored.png"), restored)
            np.save(os.path.join(outdir, f"{tag}.restored_float.npy"),
                    restored_f)
    t_stage["gfpgan_s"] = t
    meta["restored_md5"] = md5(os.path.join(outdir, f"{tag}.restored.png"))

    # 4. ParseNet (2 run)
    t = []
    for i in range(2):
        t0 = time.time()
        argmax, soft, logits = parse_soft_mask(restored, backend)
        t.append(round(time.time() - t0, 3))
        if i == 0:
            cv2.imwrite(os.path.join(outdir, f"{tag}.argmax.png"), argmax)
            np.save(os.path.join(outdir, f"{tag}.mask_logits.npy"), logits)
            cv2.imwrite(os.path.join(outdir, f"{tag}.softmask.png"),
                        (soft * 255).round().astype(np.uint8))
            np.save(os.path.join(outdir, f"{tag}.softmask_float.npy"), soft)
    t_stage["parsenet_s"] = t

    # 5. paste-back (deterministik; 1 run)
    t0 = time.time()
    final, final_f = paste_back(img, restored, soft, affine)
    t_stage["paste_s"] = [round(time.time() - t0, 3)]
    cv2.imwrite(os.path.join(outdir, f"{tag}.final.png"), final)
    np.save(os.path.join(outdir, f"{tag}.final_float.npy"), final_f)
    meta["final_md5"] = md5(os.path.join(outdir, f"{tag}.final.png"))
    meta["final_shape_hw"] = [int(final.shape[0]), int(final.shape[1])]
    meta["times_s"] = t_stage
    meta["peak_rss_mib"] = round(
        resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024, 1)
    with open(os.path.join(outdir, f"{tag}.meta.json"), "w") as f:
        json.dump(meta, f, indent=2)
    print(f"[{tag}] det={len(det)} score={meta['det_score']} "
          f"times={t_stage} rss={meta['peak_rss_mib']} MiB")
    return meta


# ---------------------------------------------------------------- compare
def psnr_u8(a, b):
    mse = float(np.mean((a.astype(np.float64) - b.astype(np.float64)) ** 2))
    return float("inf") if mse == 0 else float(20 * np.log10(255.0 / np.sqrt(mse)))


def psnr_float01(a, b):
    mse = float(np.mean((a.astype(np.float64) - b.astype(np.float64)) ** 2))
    return float("inf") if mse == 0 else float(20 * np.log10(1.0 / np.sqrt(mse)))


def compare_all():
    summary = {}
    for tag in FACES:
        td, od = (os.path.join(WORK, "torch"), os.path.join(WORK, "onnx"))
        tm = json.load(open(os.path.join(td, f"{tag}.meta.json")))
        om = json.load(open(os.path.join(od, f"{tag}.meta.json")))
        res = {"tag": tag, "torch_meta": tm, "onnx_meta": om}

        # RetinaFace: box + landmark + skor
        det_t = np.load(os.path.join(td, f"{tag}.det.npy"))
        det_o = np.load(os.path.join(od, f"{tag}.det.npy"))
        res["retinaface"] = {
            "n_torch": int(len(det_t)), "n_onnx": int(len(det_o)),
            "box_max_abs_diff_px": float(np.abs(det_t[0, 0:4] - det_o[0, 0:4]).max())
            if len(det_t) == len(det_o) else None,
            "landmark_max_abs_diff_px": float(np.abs(det_t[0, 5:15] - det_o[0, 5:15]).max())
            if len(det_t) == len(det_o) else None,
            "score_abs_diff": float(abs(det_t[0, 4] - det_o[0, 4]))
            if len(det_t) == len(det_o) else None,
        }

        # Align (harus identik: glue sama + deteksi hampir sama)
        a_t = cv2.imread(os.path.join(td, f"{tag}.aligned_512.png"))
        a_o = cv2.imread(os.path.join(od, f"{tag}.aligned_512.png"))
        d = np.abs(a_t.astype(np.int16) - a_o.astype(np.int16))
        res["aligned"] = {"md5_sama": tm["aligned_512_md5"] == om["aligned_512_md5"],
                          "max_abs_diff_u8": int(d.max()),
                          "mean_abs_diff_u8": float(d.mean())}

        # GFPGAN restored
        r_t = cv2.imread(os.path.join(td, f"{tag}.restored.png"))
        r_o = cv2.imread(os.path.join(od, f"{tag}.restored.png"))
        rf_t = np.load(os.path.join(td, f"{tag}.restored_float.npy"))
        rf_o = np.load(os.path.join(od, f"{tag}.restored_float.npy"))
        d = np.abs(r_t.astype(np.int16) - r_o.astype(np.int16))
        res["gfpgan"] = {
            "psnr_u8_db": psnr_u8(r_t, r_o),
            "psnr_float_db": psnr_float01((rf_t + 1) / 2, (rf_o + 1) / 2),
            "max_abs_diff_u8": int(d.max()),
            "mean_abs_diff_u8": float(d.mean()),
            "pct_px_berubah_u8": float((d > 0).any(axis=2).mean() * 100),
        }

        # ParseNet: argmax agreement + IoU per kelas + soft mask
        am_t = cv2.imread(os.path.join(td, f"{tag}.argmax.png"), cv2.IMREAD_UNCHANGED)
        am_o = cv2.imread(os.path.join(od, f"{tag}.argmax.png"), cv2.IMREAD_UNCHANGED)
        sm_t = np.load(os.path.join(td, f"{tag}.softmask_float.npy"))
        sm_o = np.load(os.path.join(od, f"{tag}.softmask_float.npy"))
        agree = float((am_t == am_o).mean())
        ious = {}
        for c in sorted(set(np.unique(am_t)) | set(np.unique(am_o))):
            inter = float(((am_t == c) & (am_o == c)).sum())
            union = float(((am_t == c) | (am_o == c)).sum())
            ious[str(int(c))] = round(inter / union, 6) if union else 1.0
        bin_t = sm_t > 0.5
        bin_o = sm_o > 0.5
        inter = float((bin_t & bin_o).sum())
        union = float((bin_t | bin_o).sum())
        res["parsenet"] = {
            "argmax_agreement": agree,
            "argmax_iou_per_class": ious,
            "argmax_mean_iou": float(np.mean(list(ious.values()))),
            "softmask_psnr_float_db": psnr_float01(sm_t, sm_o),
            "softmask_iou_bin05": round(inter / union, 6) if union else 1.0,
        }

        # End-to-end final
        f_t = cv2.imread(os.path.join(td, f"{tag}.final.png"))
        f_o = cv2.imread(os.path.join(od, f"{tag}.final.png"))
        ff_t = np.load(os.path.join(td, f"{tag}.final_float.npy"))
        ff_o = np.load(os.path.join(od, f"{tag}.final_float.npy"))
        d = np.abs(f_t.astype(np.int16) - f_o.astype(np.int16))
        res["end_to_end"] = {
            "psnr_u8_db": psnr_u8(f_t, f_o),
            "psnr_float_db": psnr_float01(ff_t / 255.0, ff_o / 255.0),
            "max_abs_diff_u8": int(d.max()),
            "mean_abs_diff_u8": float(d.mean()),
            "pct_px_berubah_u8": float((d > 0).any(axis=2).mean() * 100),
        }
        res["gate"] = {
            "end_to_end_psnr_u8_min_60db": res["end_to_end"]["psnr_u8_db"] >= 60,
            "softmask_iou_min_0999": res["parsenet"]["softmask_iou_bin05"] >= 0.999,
        }
        res["gate"]["LOLOS"] = all(res["gate"].values())
        with open(os.path.join(WORK, f"{tag}.parity.json"), "w") as f:
            json.dump(res, f, indent=2)
        summary[tag] = {
            "retinaface_box_max_diff_px": res["retinaface"]["box_max_abs_diff_px"],
            "gfpgan_psnr_u8_db": res["gfpgan"]["psnr_u8_db"],
            "parsenet_argmax_agreement": res["parsenet"]["argmax_agreement"],
            "parsenet_softmask_iou": res["parsenet"]["softmask_iou_bin05"],
            "end_to_end_psnr_u8_db": res["end_to_end"]["psnr_u8_db"],
            "gate_LOLOS": res["gate"]["LOLOS"],
        }
        print(f"[{tag}] e2e PSNR u8={res['end_to_end']['psnr_u8_db']:.2f} dB | "
              f"mask IoU={res['parsenet']['softmask_iou_bin05']:.6f} | "
              f"gate={'LOLOS' if res['gate']['LOLOS'] else 'GAGAL'}")
    with open(os.path.join(WORK, "parity_summary.json"), "w") as f:
        json.dump(summary, f, indent=2)
    return summary


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("mode", choices=["torch", "onnx", "compare"])
    args = ap.parse_args()
    torch.set_num_threads(2)
    os.makedirs(os.path.join(WORK, "inputs"), exist_ok=True)
    for tag, p in FACES.items():
        dst = os.path.join(WORK, "inputs", f"{tag}.png")
        if not os.path.exists(dst):
            shutil.copyfile(p, dst)

    if args.mode == "compare":
        compare_all()
        return 0

    backend = TorchBackend() if args.mode == "torch" else OrtBackend()
    outdir = os.path.join(WORK, args.mode)
    os.makedirs(outdir, exist_ok=True)
    for tag, p in FACES.items():
        run_pipeline(tag, p, backend, outdir)
    print(f"backend={args.mode} load_s={backend.times} "
          f"peak_rss={round(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024, 1)} MiB")
    with open(os.path.join(outdir, "backend.json"), "w") as f:
        json.dump({"backend": args.mode, "load_s": backend.times,
                   "peak_rss_mib": round(resource.getrusage(
                       resource.RUSAGE_SELF).ru_maxrss / 1024, 1)},
                  f, indent=2)
    return 0


if __name__ == "__main__":
    sys.exit(main())
