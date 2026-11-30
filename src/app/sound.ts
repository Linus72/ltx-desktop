import { useSettings } from "../stores/settings";
import { subscribeFills } from "./fills";

let ctx: AudioContext | null = null;

function beep(buy: boolean) {
  ctx ??= new AudioContext();
  const o = ctx.createOscillator();
  const g = ctx.createGain();
  o.frequency.value = buy ? 880 : 660;
  g.gain.setValueAtTime(0.08, ctx.currentTime);
  g.gain.exponentialRampToValueAtTime(0.0001, ctx.currentTime + 0.18);
  o.connect(g).connect(ctx.destination);
  o.start();
  o.stop(ctx.currentTime + 0.2);
}

export function installFillSound() {
  subscribeFills((fills) => {
    if (!useSettings.getState().s?.fillSound || !fills[0]) return;
    beep(fills[0].isBuy);
  });
}
