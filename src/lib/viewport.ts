import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";

export function useViewport() {
  const [size, setSize] = useState({ w: window.innerWidth, h: window.innerHeight });
  useEffect(() => {
    const onResize = () => setSize({ w: window.innerWidth, h: window.innerHeight });
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);
  return size;
}

export function useFullscreen() {
  const [full, setFull] = useState(false);
  useEffect(() => {
    let alive = true;
    const win = getCurrentWindow();
    const check = () =>
      void win
        .isFullscreen()
        .then((v) => alive && setFull(v))
        .catch(() => {});
    check();
    window.addEventListener("resize", check);
    return () => {
      alive = false;
      window.removeEventListener("resize", check);
    };
  }, []);
  return full;
}
