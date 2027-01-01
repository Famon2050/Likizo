import { useEffect, useRef, useState } from "react";
import jsQR from "jsqr";

/** Shows the camera until it sees a code that `accept` likes. */
export function Scan({ accept, onCancel }: { accept: (text: string) => boolean; onCancel: () => void }) {
  const video = useRef<HTMLVideoElement>(null);
  const [problem, setProblem] = useState("");

  useEffect(() => {
    let live = true, stream: MediaStream | null = null, timer = 0;
    const canvas = document.createElement("canvas");
    const look = () => {
      const v = video.current;
      if (!live || !v) return;
      if (v.videoWidth) {
        const scale = Math.min(1, 800 / v.videoWidth);
        canvas.width = v.videoWidth * scale; canvas.height = v.videoHeight * scale;
        const ctx = canvas.getContext("2d", { willReadFrequently: true })!;
        ctx.drawImage(v, 0, 0, canvas.width, canvas.height);
        const found = jsQR(ctx.getImageData(0, 0, canvas.width, canvas.height).data, canvas.width, canvas.height);
        if (found && accept(found.data)) return;
      }
      timer = window.setTimeout(look, 200);
    };
    navigator.mediaDevices.getUserMedia({ video: { facingMode: "environment" } }).then(async (s) => {
      if (!live) return s.getTracks().forEach((t) => t.stop());
      stream = s;
      video.current!.srcObject = s;
      await video.current!.play();
      look();
    }).catch(() => live && setProblem("The camera could not be opened. Allow it for this app, or type the code instead."));
    return () => { live = false; clearTimeout(timer); stream?.getTracks().forEach((t) => t.stop()); };
    // the camera is opened once
  }, []);

  return (
    <div className="scan">
      {problem ? <p className="error" role="alert">{problem}</p> : <video ref={video} playsInline muted aria-label="Camera: point it at the code on your computer" />}
      <button className="quiet" onClick={onCancel}>Cancel</button>
    </div>
  );
}
