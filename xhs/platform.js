'use strict';
// Service calls go through the mini-tool bridge. Without it, progress is session-only.
const sdk = () => window.xhs && window.xhs.miniTool;
const device = {
  inset:0,
  async read(key) {
    const app = sdk();
    if (!app || !app.getStorage) return null;
    const saved = await app.getStorage({key:key});
    return saved && saved.data;
  },
  async store(key, value) {
    const app = sdk();
    if (app && app.setStorage) await app.setStorage({key:key, data:value});
  },
  listen(press, visibility, resize) {
    async function measure() {
      const app = sdk();
      if (!app || !app.getWindowInfo) return;
      try {
        const info = await app.getWindowInfo();
        const safe = info.safeArea || {}, menu = info.menuButtons || {};
        const bar = menu.capsule ? [menu.capsule] : [menu.back, menu.me, menu.share];
        const top = Math.max(safe.top || 0, ...bar.map(button => button && button.bottom || 0));
        const bottom = Math.max(0, (info.windowHeight || innerHeight) - (safe.bottom || innerHeight));
        document.documentElement.style.setProperty('--safe-top', top + 'px');
        document.documentElement.style.setProperty('--safe-bottom', bottom + 'px');
        device.inset = top + bottom;
        resize();
      } catch (e) { /* A missing bridge should not prevent reading. */ }
    }
    window.addEventListener('resize', measure);
    measure();
  }
};
startStorybook(device);
