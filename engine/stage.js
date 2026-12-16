// Stage coordinates and the anchors in each atlas use the same 1280 × 720 space.
class PaperStage {
  constructor(canvas, book, repaint) {
    this.book = book;
    this.art = book.art;
    for (const actor of Object.values(book.art.actors)) {
      actor.faceParts = new Set(Object.values(actor.rig.faces || {}));
    }
    this.ctx = canvas.getContext('2d');
    this.cache = new Map();
    this.repaint = repaint;
    this.layer = document.createElement('canvas');
    this.layer.width = canvas.width;
    this.layer.height = canvas.height;
    this.ink = this.layer.getContext('2d');
  }

  image(url) {
    if (!url) return null;
    let img = this.cache.get(url);
    if (!img) {
      img = new Image();
      img.onload = this.repaint;
      img.src = url;
    } else this.cache.delete(url);
    this.cache.set(url, img);
    // Keep two casts and their backdrops available across a curtain change.
    if (this.cache.size > 12) this.cache.delete(this.cache.keys().next().value);
    return img.complete && img.naturalWidth ? img : null;
  }

  prepare(line) {
    this.image(this.art.backgrounds[line.bg]);
    for (const actor of line.cast) this.image(this.art.actors[actor.id].sheet);
    this.image(this.art.props[line.prop]);
  }

  static key(track, at) {
    if (!track.length) return null;
    if (track.length === 1 || at <= track[0][0]) return track[0];
    let hi = track.length-1, lo = 0;
    if (at >= track[hi][0]) return track[hi];
    while (hi - lo > 1) {
      const m = (hi + lo) >> 1;
      if (track[m][0] > at) hi = m;
      else lo = m;
    }
    const a = track[lo], b = track[hi], t = (at - a[0]) / (b[0] - a[0]);
    return a.map((x, i) => x + t * (b[i] - x));
  }

  actor(c, role, scene, ms, duration, shade, cover) {
    const actor = this.art.actors[role.id];
    const sheet = this.image(actor.sheet);
    if (!sheet) return;
    const rig = actor.rig, left = role.side === 'left';
    const dir = left ? 1 : -1, t = ms / 1000;
    const both = scene.cast.length > 1;
    const focused = !both || !scene.focus || scene.focus === '*' || scene.focus === role.id;
    const inset = cover ? 330 : scene.prop ? 316 : both ? (focused ? 330 : 235) : 465;
    const x = (left ? inset : 1280 - inset) + dir * (8 * Math.sin(t * .75) - 117 * shade);
    const y = (both && !focused ? 286 : 240) + 5 * Math.sin(t * 1.5 + dir);
    const scale = actor.scale * (both ? (focused ? .94 : .77) : 1.02)
                  * (1 + .015 * Math.sin(t * 1.13)) * (1 - shade * .12);
    const factor = Math.min(1, duration / Math.max(1, role.at_ms + role.duration_ms));
    const fraction = (ms - role.at_ms * factor) / Math.max(1, role.duration_ms * factor);
    const action = fraction >= 0 && fraction <= 1 && rig.actions[role.action] ? role.action : 'idle';
    const tracks = rig.actions[action];
    const phase = action === 'idle' ? (t / 4) % 1 : fraction;
    const faces = rig.faces || {};
    const blink = (t + (left ? 0 : 1.1)) % 4 > 3.88;
    const talking = scene.speaker === role.id && Math.sin(t*21) > 0;
    const face = blink && faces.blink !== undefined ? faces.blink :
      talking && faces.talk !== undefined ? faces.talk :
      faces[role.mood] === undefined ? faces.calm : faces[role.mood];
    const uv = actor.original_size || [sheet.naturalWidth, sheet.naturalHeight];
    const u = sheet.naturalWidth / uv[0], v = sheet.naturalHeight / uv[1];
    const lean = {listen:-1.5, delight:-2, worry:2.8, impatient:2.3, wonder:-2.5, call:1}[role.mood] || 0;
    c.save();
    c.translate(x, y);
    c.rotate(dir * (lean + 1.2 * Math.sin(t * .81)) * Math.PI / 180);
    c.scale(scale * dir * (actor.flip ? -1 : 1), scale);
    for (let i=0; i<rig.parts.length; i++) {
      if (actor.faceParts.has(i) && face !== i) continue;
      const pose = PaperStage.key(tracks[i], phase);
      if (!pose || pose[6] < .001 || Math.abs(pose[4] * pose[5]) < .00001) continue;
      const rect = rig.parts[i], w = rect[2], h = rect[3];
      c.save();
      c.globalAlpha = Math.min(1, pose[6]);
      c.translate(pose[1], pose[2]);
      c.rotate(pose[3] * Math.PI / 180);
      c.scale(pose[4], pose[5]);
      c.drawImage(sheet, rect[0]*u, rect[1]*v, w*u, h*v, -w/2, -h/2, w, h);
      c.restore();
    }
    c.restore();
  }

  gradient(x, y, r, a, b) {
    const c = this.ctx, fill = c.createRadialGradient(x,y,0,x,y,r);
    fill.addColorStop(0, a);
    fill.addColorStop(1, b);
    c.fillStyle = fill;
    c.fillRect(0,0,1280,720);
  }

  effects(name, t, p) {
    const c = this.ctx;
    c.save();
    c.lineCap = 'round';
    c.lineWidth = 3;
    c.fillStyle = c.strokeStyle = '#ffedba';
    const turn = Math.PI * 2;
    const spark = (x,y,r) => {
      c.beginPath();c.arc(x,y,r,0,turn);c.fill();
    };
    if (name === 'steam' || name === 'geyser' || name === 'spout' || name === 'eruption') {
      c.strokeStyle = name === 'eruption' ? '#ffa541' : '#f6faff';
      const strong = name !== 'steam';
      for (let i=0;i<(strong?27:8);i++) {
        const step = (t * (strong ? .8 : .37) + i*.179) % 1;
        const x = 640 + Math.sin(i+t)*66*step, y = 481 - step * (strong?451:247);
        c.globalAlpha = Math.sin(Math.PI*step) * .47;
        c.lineWidth = 3+i%6;
        c.beginPath();c.moveTo(x,y);
        c.bezierCurveTo(x+31,y-42,x-43,y-55,x,y-96);c.stroke();
      }
    } else if (['water','waves','sail'].includes(name)) {
      c.strokeStyle = '#bbf4ff';
      for(let i=0;i<25;i++) {
        const x = 90+i*293%1100, y = 414+i*47%170+7*Math.sin(i+t*1.84);
        c.globalAlpha = .26+.18*Math.sin(t+i);
        c.beginPath();c.moveTo(x,y);c.quadraticCurveTo(x+45,y-9,x+89,y);c.stroke();
      }
      if (name === 'sail') {
        c.globalAlpha=.87; c.fillStyle='#f5d597';
        c.translate(670+70*p,383+5*Math.sin(t));c.rotate(.07*Math.sin(2*t));
        c.beginPath();c.moveTo(0,0);c.lineTo(2,-146);c.quadraticCurveTo(88,-97,105,-16);c.closePath();c.fill();
        c.fillStyle='#33221a';c.fillRect(-47,0,172,13);
      }
    } else if (name === 'gulls') {
      c.strokeStyle = '#fff7dc'; c.lineWidth=4;
      for (let i=0;i<6;i++) {
        const x = (i*139+95*t)%1400 -60, y = 130+i*143%173, w=20+i*3, h=10*Math.sin(t*4+i);
        c.beginPath(); c.moveTo(x-w,y+h);c.quadraticCurveTo(x-9,y-8,x,y+6);
        c.quadraticCurveTo(x+9,y-8,x+w,y+h);c.stroke();
      }
    } else if (name === 'echo') {
      c.strokeStyle='#9fe8fa';
      for(let i=0;i<5;i++){
        const q=(t/2+i/5)%1;c.globalAlpha=.7*(1-q);
        c.beginPath();c.ellipse(640,301,410*q,199*q,0,0,turn);c.stroke();
      }
    } else if (['lantern','glow','ballfire'].includes(name)) {
      const x=510+148*Math.sin(2*p), y=346+83*Math.cos(t);
      this.gradient(x,y,231,name==='ballfire'?'#c9ecff':'#ffcb69aa','#ffdc9100');
    } else if (name === 'rainbow') {
      ['#fda99e','#ffbe6b','#ffe68d','#77d59f','#84b8f4'].forEach((color, i) => {
        c.globalAlpha=.38;c.strokeStyle=color;c.lineWidth=15;
        c.beginPath();c.arc(620,608,522-i*15,Math.PI,turn);c.stroke();
      });
    } else if (name === 'shadow') {
      c.fillStyle='#061817a3';c.beginPath();c.moveTo(85,110);c.lineTo(256,15);c.lineTo(627,564-90*p);
      c.closePath();c.fill();
    } else if (name === 'flash' || name === 'lightning') {
      c.fillStyle='rgba(223,248,255,'+(.5*Math.pow(Math.max(0,Math.cos(p*21-7)),26))+')';
      c.fillRect(0,0,1280,720);
    } else if (name === 'boulder' || name === 'jugglery') {
      c.fillStyle='#946643';c.strokeStyle='#cf9953';
      for(let i=0;i<7;i++) {
        const q=(p+i*.37)%1;
        const x=560+150*Math.sin(q*turn), y=name==='boulder'?q*q*760:347-201*Math.sin(q*Math.PI);
        spark(x,y,12+i*3);c.stroke();
      }
    } else if (name === 'initials') {
      c.font='bold 112px Georgia';c.textAlign='center';c.fillStyle='#d7ac72';c.fillText('A. S.',640,355);
    } else {
      const rising = name==='embers' || !name;
      for(let i=0;i<39;i++) {
        const q=(t*(.05+i%5*.012)+.137*i)%1;
        const x=42+i*377%1211+17*Math.sin(t+i), y=(rising?1-q:q)*708;
        c.globalAlpha=.55*Math.sin(q*Math.PI);
        if(name==='rain'||name==='wind') {
          c.beginPath();c.moveTo(x,y);c.lineTo(x+(name==='rain'?18:106),y-(name==='rain'?74:6));c.stroke();
        } else if (name==='stars'||name==='sparkle') {
          const m=11*Math.pow(Math.max(0,Math.cos(t*1.8+i)),4);
          c.fillRect(x-m,y,2*m,2);c.fillRect(x,y-m,2,2*m);
        } else {
          c.fillStyle = name==='snow'?'#ffffff':name==='ash'?'#534d42':rising?'#ffca76':'#ffe6ad';
          spark(x,y,(name==='leaves'||name==='finale'?3:1)+i%4);
        }
      }
    }
    c.restore();
  }

  draw(line, ms, duration, cover, kind, amount) {
    const c = this.ctx, t = ms / 1000, progress = Math.min(1, ms / duration);
    const shade = kind === 'shadow' ? amount : 0;
    c.fillStyle = '#143538';c.fillRect(0,0,1280,720);
    const bg = this.image(this.art.backgrounds[line.bg]);
    if (bg) {
      const scale=Math.max(1280/bg.naturalWidth,720/bg.naturalHeight)*(1.055+.02*progress);
      const w=bg.naturalWidth*scale,h=bg.naturalHeight*scale;
      c.drawImage(bg,(1280-w)/2+18*Math.sin(t*.35),(720-h)/2+12*Math.cos(t*.27),w,h);
    }
    c.fillStyle=line.effect==='dark'?'#06141f85':line.effect==='blackout'?'#041018e6':'#04151b25';
    c.fillRect(0,0,1280,720);
    this.gradient(640,320,707,'#16363c00','#091117b8');
    if (!cover) this.effects(line.effect, t, progress);
    if (shade > 0) {
      c.save();c.globalAlpha=shade;
      this.gradient(640,309,823,'#fff7c6','#ac4925');
      c.strokeStyle='rgba(101,41,26,.32)';
      c.lineWidth=2;
      c.beginPath();c.arc(640,300,208,0,2*Math.PI);c.stroke();
      for(let i=0;i<94;i++){
        const a=i*.067+shade*.32;
        c.beginPath();c.moveTo(640+219*Math.sin(a),300+219*Math.cos(a));
        c.lineTo(640+242*Math.sin(a),300+242*Math.cos(a));c.stroke();
      }
      c.restore();
    }
    const roles = line.cast.slice().sort((a,b) => Number(a.id===line.focus)-Number(b.id===line.focus));
    for (const actor of roles) {
      const dim = roles.length>1 && line.focus && line.focus!=='*' && line.focus!==actor.id;
      if (shade>0 || dim) {
        const ink = this.ink;
        ink.clearRect(0,0,1280,720);
        this.actor(ink,actor,line,ms,duration,shade,cover);
        ink.save();
        ink.globalCompositeOperation='source-atop';
        ink.globalAlpha=Math.max(dim ? .42 : 0,Math.min(1,shade*1.4));
        ink.fillStyle=shade>.25?'#422025':'#081925';
        ink.fillRect(0,0,1280,720);
        ink.restore();
        c.globalAlpha=1-Math.max(0,shade-.8)*5;
        c.drawImage(this.layer,0,0);c.globalAlpha=1;
      } else this.actor(c,actor,line,ms,duration,0,cover);
    }
    const prop = this.image(this.art.props[line.prop]);
    if (prop) {
      const s = Math.min(486/prop.naturalWidth,378/prop.naturalHeight);
      c.save();
      c.globalAlpha = (1-shade)*Math.min(1,t*2.3);
      c.translate(roles.length?(roles[0].side==='left'?944:336):640,309+7*Math.sin(t*1.6));
      c.rotate(.03*Math.sin(t)+(line.effect==='fan' ? .16*Math.sin(t*7):0));
      c.drawImage(prop,-s*prop.naturalWidth/2,-s*prop.naturalHeight/2,s*prop.naturalWidth,s*prop.naturalHeight);c.restore();
    }
    if (kind==='fade' && amount>0) {
      c.fillStyle='rgba(5,20,25,'+amount+')';c.fillRect(0,0,1280,720);
    }
  }
}
