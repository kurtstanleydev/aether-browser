/**
 * Apple-style Taptic Engine micro-acoustic haptics synthesizer
 * Uses HTML5 Web Audio API to create zero-latency, tactile click feedback
 * completely offline with zero external audio assets.
 */

let audioCtx: AudioContext | null = null;
let hapticsEnabled = true;

function getAudioContext(): AudioContext | null {
  if (typeof window === 'undefined') return null;
  if (!audioCtx) {
    const AudioContextClass = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (AudioContextClass) {
      audioCtx = new AudioContextClass();
    }
  }
  if (audioCtx && audioCtx.state === 'suspended') {
    audioCtx.resume().catch(() => {});
  }
  return audioCtx;
}

export type HapticType = 'tap' | 'click' | 'pop' | 'snap' | 'whisper';

export function playHaptic(type: HapticType = 'tap') {
  if (!hapticsEnabled) return;
  try {
    const ctx = getAudioContext();
    if (!ctx) return;

    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();

    osc.connect(gain);
    gain.connect(ctx.destination);

    switch (type) {
      case 'tap':
        // Soft subtle tab click (Force Touch light tap)
        osc.type = 'sine';
        osc.frequency.setValueAtTime(110, now);
        osc.frequency.exponentialRampToValueAtTime(45, now + 0.012);
        gain.gain.setValueAtTime(0.04, now);
        gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.012);
        osc.start(now);
        osc.stop(now + 0.012);
        break;

      case 'click':
        // Crisp mechanical switch click (Traffic light or button toggle)
        osc.type = 'triangle';
        osc.frequency.setValueAtTime(160, now);
        osc.frequency.exponentialRampToValueAtTime(60, now + 0.016);
        gain.gain.setValueAtTime(0.05, now);
        gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.016);
        osc.start(now);
        osc.stop(now + 0.016);
        break;

      case 'pop':
        // Pleasant bubble pop (New Tab or navigation submit)
        osc.type = 'sine';
        osc.frequency.setValueAtTime(240, now);
        osc.frequency.exponentialRampToValueAtTime(120, now + 0.025);
        gain.gain.setValueAtTime(0.045, now);
        gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.025);
        osc.start(now);
        osc.stop(now + 0.025);
        break;

      case 'snap':
        // Window minimize/maximize snap
        osc.type = 'sine';
        osc.frequency.setValueAtTime(180, now);
        osc.frequency.exponentialRampToValueAtTime(70, now + 0.018);
        gain.gain.setValueAtTime(0.06, now);
        gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.018);
        osc.start(now);
        osc.stop(now + 0.018);
        break;

      case 'whisper':
        // Ultra-light hover tick
        osc.type = 'sine';
        osc.frequency.setValueAtTime(90, now);
        gain.gain.setValueAtTime(0.015, now);
        gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.008);
        osc.start(now);
        osc.stop(now + 0.008);
        break;
    }
  } catch {
    // Audio context safely ignored if blocked by autoplay policy
  }
}

export function toggleHaptics(): boolean {
  hapticsEnabled = !hapticsEnabled;
  return hapticsEnabled;
}

export function isHapticsEnabled(): boolean {
  return hapticsEnabled;
}
