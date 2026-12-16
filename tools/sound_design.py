"""Reproduce Storybook's original mono effects. Requires numpy, scipy, soundfile."""
from pathlib import Path
import numpy as np
import soundfile as sf
from scipy.signal import butter, sosfilt

ROOT = Path(__file__).resolve().parents[1] / "data/verne/audio/sfx"
ROOT.mkdir(parents=True, exist_ok=True)
SR = 24000
rng = np.random.default_rng(1886)


def noise(t, low, high):
    x = sosfilt(butter(3, (low, high), fs=SR, btype="band", output="sos"),
                rng.standard_normal(len(t)))
    return x / x.std()


def render(name, seconds, generate):
    t = np.arange(round(SR * seconds)) / SR
    signal = generate(t) * np.clip(t * 80, 0, 1) * np.clip((seconds - t) * 7, 0, 1)
    signal *= 0.72 / np.max(np.abs(signal))
    sf.write(ROOT / (name + ".ogg"), signal, SR, subtype="VORBIS", compression_level=0.58)


def bell(t):
    return sum(gain * np.exp(-decay * t) * np.sin(2 * np.pi * hz * t)
               for hz, gain, decay in [(217, .48, 1.4), (432, 1, 1.6),
                                      (434, .24, 1.5), (518, .41, 2), (647, .35, 2.8),
                                      (874, .18, 3.3), (1272, .26, 4.8), (2310, .14, 8)])


def steps(t):
    result = np.zeros_like(t)
    for i, at in enumerate([.04, .34, .60, .86, 1.1, 1.34]):
        u = np.maximum(t - at, 0)
        result += (1 - np.exp(-1400*u)) * np.exp(-23*u) * (.5 + i*.09) * (
            noise(t, 90, 335) + .48 * noise(t, 1000, 3700)
            + np.sin(2*np.pi*(127 - u*170)*u))
    return result


def drops(t):
    result = noise(t, 1200, 4900) * .046
    for start in (.08, .55, .78, 1.35):
        u = t - start
        pitch = rng.uniform(380, 720)
        pulse = (u >= 0)*np.exp(-30*np.maximum(u, 0))*np.sin(2*np.pi*pitch*(u+7*u*u))
        result += pulse + .19 * np.roll(pulse, 4300) + .08 * np.roll(pulse, 6600)
    return result


render('bell', 2.6, bell)
render('steps', 1.7, steps)
render('paper', .83, lambda t: noise(t, 850, 8200) * (
    .18*np.exp(-2600*(t-.08)**2) + .32*np.exp(-62*(t-.24)**2)
    + .9*np.exp(-150*(t-.42)**2) + .76*np.exp(-550*(t-.57)**2)))
render('wind', 3.4, lambda t: (noise(t, 62, 520) + .25*noise(t, 750, 1400))
       * np.sin(np.pi*t/3.4)**2 * (.82+.18*np.sin(5*t)))
render('water', 2.0, drops)
render('surf', 3.8, lambda t: (noise(t, 90, 650)+.58*noise(t, 650, 4800))
       * np.sin(np.pi*t/3.8) * (.74+.23*np.sin(2.4*t)))
render('thunder', 3.1, lambda t: noise(t, 38, 220)*np.exp(-1.5*t)
       + .22*noise(t, 220, 1800)*np.exp(-6*t) + .32*noise(t, 55, 180)*np.exp(-7*(t-1.1)**2))
