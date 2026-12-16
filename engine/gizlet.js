// A sandboxed Gizlet frame receives both controls and saves from its host.
import { guest, TARGETS } from '/sdk/input/1.js';
const input = guest();
if (input.hosted) document.documentElement.classList.add('hosted');
startStorybook({
  hosted: input.hosted,
  ready: input.ready,
  read: key => input.storage.getItem(key),
  store: (key, value) => input.storage.setItem(key, value),
  listen(press, visibility, resize) {
    let visible = true;
    function tick() {
      if (visible !== input.active()) {
        visible = input.active();
        visibility(visible);
      }
      const state = input.poll();
      if (visible) state.presses.forEach((held, i) => { if (held) press(TARGETS[i]); });
      requestAnimationFrame(tick);
    }
    window.addEventListener('gizlet:resize', resize);
    tick();
  }
});
