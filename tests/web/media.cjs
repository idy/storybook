'use strict';
// Rendering sweep of a static browser build or an unpacked mini-tool.
const assert=require('node:assert/strict'), path=require('node:path');
const {pathToFileURL}=require('node:url');
const {chromium}=require(process.env.PLAYWRIGHT || 'playwright');

async function verify(browser, directory) {
  const errors=[], page=await browser.newPage({viewport:{width:640,height:480}});
  page.on('pageerror',e=>errors.push(e.message));
  page.on('console',m=>{if(m.type()==='error')errors.push(m.text().slice(0,120))});
  await page.goto(pathToFileURL(path.resolve(directory,'index.html')).href);
  await page.waitForSelector('#room[data-ready]');
  const report=await page.evaluate(async()=>{
    const pictures=new Map(),voices=new Map();
    let scenes=0;
    for(const book of window.storyBooks) {
      const score=new StoryScore(book);
      const canvas=document.createElement('canvas');
      canvas.width=1280;
      canvas.height=720;
      const stage=new PaperStage(canvas,book,()=>{});
      const assets=Object.values(book.art.backgrounds).concat(
        Object.values(book.art.actors).map(a=>a.sheet),Object.values(book.art.props));
      for(const url of assets) {
        const image=new Image();
        image.src=url;
        await image.decode();
        pictures.set(url,image);
      }
      stage.image=url=>{
        if(url && !pictures.has(url))throw Error('Undecoded image: '+url);
        return pictures.get(url);
      };
      for(const line of score.lines) {
        scenes++;
        if(!book.art.backgrounds[line.bg])throw Error('Missing backdrop: '+line.id);
        const duration=score.duration(line);
        stage.draw(line,duration*.49,duration,false,'cut',0);
        for(const v of Object.values(line.voice))voices.set(v.file,Math.max(v.end_ms,voices.get(v.file)||0));
      }
      for(const url of Object.values(book.sounds))voices.set(url,0);
    }
    const keys=Array.from(voices.keys());
    let maxDiff=0;
    for(let i=0;i<keys.length;i+=8) {
      await Promise.all(keys.slice(i,i+8).map(key=>new Promise((resolve,reject)=>{
        const audio=new Audio();
        audio.preload='metadata';
        audio.onloadedmetadata=()=>{
          const delta=Math.abs(audio.duration*1000-voices.get(key));
          if(!Number.isFinite(audio.duration)||audio.duration<=0||voices.get(key)&&delta>100) {
            return reject(Error('Media duration mismatch: '+key+' ('+delta+' ms)'));
          }
          if(voices.get(key))maxDiff=Math.max(maxDiff,delta);
          audio.onerror=null;
          audio.removeAttribute('src');
          resolve();
        };
        audio.onerror=()=>reject(Error('Cannot decode '+key));
        audio.src=key;
      })));
    }
    return {images:pictures.size,clips:keys.length,scenes,maxDurationDeltaMs:Math.round(maxDiff)};
  });
  assert.deepEqual(errors,[]);
  console.log(directory,report);
  await page.close();
}

(async()=>{
  const dirs=process.argv.slice(2);
  assert(dirs.length, 'Pass a web build directory or an unpacked mini-tool');
  const b=await chromium.launch({headless:true,executablePath:process.env.CHROME_BIN||undefined});
  try{
    for(const dir of dirs)await verify(b,dir);
  }finally{await b.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
