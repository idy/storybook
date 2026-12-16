// Compose the store illustration from the shipping atlas and pose keys.
const {chromium}=require(process.env.PLAYWRIGHT||'../tests/web/node_modules/playwright');
const fs=require('node:fs'),path=require('node:path');
const dir=path.join(__dirname,'../data/verne/art');
const data=(name,mime)=>'data:image/'+mime+';base64,'+fs.readFileSync(name).toString('base64');
(async()=>{
 const b=await chromium.launch({headless:true,executablePath:process.env.CHROME_BIN||undefined});
 try {
 const p=await b.newPage();
 await p.addScriptTag({path:path.join(__dirname,'../engine/stage.js')});
 const labels=['axel','prof'],actors={};
 for(const k of labels)actors[k]={image:data(path.join(dir,'actors/'+k+'.png'),'png'),rig:JSON.parse(fs.readFileSync(path.join(dir,'actors/'+k+'.json'),'utf8'))};
 const result=await p.evaluate(async({mark,floor,actors})=>{
  const load=async src=>{const im=new Image();im.src=src;await im.decode();return im};
  const scene=document.createElement('canvas');
  scene.width=scene.height=512;
  const c=scene.getContext('2d');
  c.drawImage(await load(mark),0,0);
  const icon=scene.toDataURL();
  scene.width=1920;scene.height=1080;
  c.drawImage(await load(floor),0,0,1920,1080);
  const shade=c.createLinearGradient(0,0,0,1080);shade.addColorStop(0,'#071e2f98');shade.addColorStop(.51,'#01333116');shade.addColorStop(1,'#001420bf');c.fillStyle=shade;c.fillRect(0,0,1920,1080);
  c.save();c.translate(960,436);c.strokeStyle='#feeaad85';c.lineWidth=2;
  for(const radius of [362,372,421]){c.beginPath();c.arc(0,0,radius,0,2*Math.PI);c.stroke()}
  for(let i=0;i<96;i++){c.rotate(Math.PI/48);c.beginPath();c.moveTo(0,372);c.lineTo(0,i%4===0?411:392);c.stroke()}c.restore();
  const star=(x,y,h)=>{c.save();c.translate(x,y);c.scale(h,h);c.fillStyle='#fff0b4';c.beginPath();c.moveTo(0,-2);c.quadraticCurveTo(.18,-.18,1.5,0);c.quadraticCurveTo(.18,.18,0,2);c.quadraticCurveTo(-.18,.18,-1.5,0);c.quadraticCurveTo(-.18,-.18,0,-2);c.fill();c.restore()};
  for(let i=1;i<=57;i++)star((i*109.2)%1840+40,(i*23.94)%710+65,1.8+(i%9)*.85);
  for(const [id,left,x,y,size,mood] of [['prof',false,1550,394,-2.08,'wonder'],['axel',true,425,395,1.86,'delight']]){
   const a=actors[id],rig=a.rig,tex=await load(a.image),faces=Object.values(rig.faces),track=rig.actions[left?'a':'b'];
   c.save();c.translate(x,y);c.scale(size,Math.abs(size));
   for(let i=0;i<track.length;i++){
    if(faces.includes(i)&&i!==rig.faces[mood])continue;
    const key=PaperStage.key(track[i],left?.48:.5);if(!key||key[6]<.005)continue;
    const [u,v,w,h]=rig.parts[i];c.save();c.translate(key[1],key[2]);c.rotate(key[3]*Math.PI/180);c.scale(key[4],key[5]);c.globalAlpha=key[6];c.drawImage(tex,u,v,w,h,-w/2,-h/2,w,h);c.restore();
   }
   c.restore()
  }
  const vignette=c.createLinearGradient(0,540,0,1080);vignette.addColorStop(0,'#071b2200');vignette.addColorStop(.6,'#05191fc5');vignette.addColorStop(1,'#061922fd');c.fillStyle=vignette;c.fillRect(0,540,1920,540);
  c.textAlign='center';c.font='bold 166px Georgia,serif';
  const title='Shadow Theatre',width=Math.min(1500,c.measureText(title).width);
  c.shadowColor='#06131f';c.shadowBlur=18;c.shadowOffsetY=9;c.fillStyle='#ffe6a3';c.fillText(title,960,916,width);c.shadowColor='transparent';
  c.strokeStyle='#fed586';c.lineWidth=3;
  for(const d of [34,45])c.strokeRect(d,d,1920-d*2,1080-d*2);
  for(const x of [40,1880])for(const y of [40,1040])star(x,y,14);
  for(const side of [-1,1])star(960+side*(width/2+54),863,12);
  star(960,977,12);
  for(const side of [-1,1]){c.beginPath();c.moveTo(960+side*35,977);c.lineTo(960+side*345,977);c.stroke()}
  return {icon,cover:scene.toDataURL()};
 },{mark:data(path.join(__dirname,'icon.svg'),'svg+xml'),floor:data(path.join(dir,'bg/ocean.jpg'),'jpeg'),actors});
 for(const [name,url] of Object.entries(result))fs.writeFileSync(path.join(__dirname,name+'.png'),Buffer.from(url.split(',')[1],'base64'));
 }finally{await b.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
