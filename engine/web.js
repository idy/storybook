'use strict';
const page = document.documentElement;
function updateFullscreen(resize) {
  page.classList.toggle('full',!!document.fullscreenElement);
  resize();
}
startStorybook({
  links:true,
  chapter:location.hash.match(/^#ch(\d+)(?:-(\d+))?$/),
  params:new URLSearchParams(location.search),
  read:key=>localStorage.getItem(key),
  store:(key,value)=>localStorage.setItem(key,value),
  fullscreen(resize){
    const enter=!page.classList.contains('full');
    page.classList.toggle('full',enter);
    if(enter&&page.requestFullscreen&&document.fullscreenEnabled)page.requestFullscreen().catch(()=>{});
    if(!enter&&document.fullscreenElement)document.exitFullscreen().catch(()=>{});
    resize();
  },
  listen(press, visibility, resize){
    document.addEventListener('fullscreenchange',()=>updateFullscreen(resize));
    document.addEventListener('keydown',event=>{
      if(event.ctrlKey||event.altKey||event.metaKey)return;
      const key=event.code;
      if(key==='Escape'){
        if(!document.getElementById('overlay').hidden)press('b');
        else if(page.classList.contains('full'))document.getElementById('wide').click();
        return;
      }
      if(event.target.matches('select,input'))return;
      if(event.target.closest('button,a')&&['Enter','Space'].includes(key))return;
      const action={
        ArrowLeft:'left',ArrowRight:'right',ArrowUp:'up',ArrowDown:'down',
        Space:'a',Enter:'a',KeyM:'start',KeyV:'y',KeyQ:'l1',KeyE:'r1',
        KeyL:'x',Backspace:'select'
      }[key];
      if(action){event.preventDefault();if(!event.repeat||key.startsWith('Arrow'))press(action)}
      if(key==='KeyF'&&!event.repeat)document.getElementById('wide').click();
    });
  }
});
