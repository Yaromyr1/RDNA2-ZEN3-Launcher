
(() => {
  "use strict";
  function makeCurve(id) {
    const canvas = document.getElementById(id);
    const context = canvas.getContext("2d");
    const bandLabel = document.getElementById(id+"Band");
    const description = document.getElementById(id+"Info");
    const reduceMotion = matchMedia("(prefers-reduced-motion: reduce)");
    const edges = [2000,1536,1024,768,512,384,256,192,128,96,64,32,16,8];
    const width = 640, height = 292, centerX = 320, centerY = 182;
    let factor = 120, target = 30, active = false, request = 0, lastProgress = 0, lastFps = 8;
    let waits = [], boundaries = [], population = false, range = "all";
    const project = (x,y,z=0) => [centerX+(x-y)*0.98,centerY+(x+y)*0.32-z];
    const radius = i => 204*Math.pow(1-i/(edges.length+1),0.9);
    const format = n => n.toLocaleString("en-US");
    const startingFps = () => Math.max(1,Math.round(target*.27));
    const bandNames = ["Beyond 2,000", ...edges.slice(1).map((edge,i)=>format(edge)+"–"+format(edges[i])), "Within 8"];
    const markers = [
      {distance:2000, angle:.17, labelX:540, labelY:220, align:"left"},
      {distance:512, angle:2.20, labelX:212, labelY:249, align:"right"},
      {distance:64, angle:.95, labelX:394, labelY:225, align:"left"},
    ];
    const scene = [
      ["building",0,210,28], ["tree",0,333,24], ["crates",0,24,20],
      ["tree",1,156,23], ["building",1,272,24], ["tree",2,311,21],
      ["building",3,179,22], ["crates",4,5,19], ["tree",5,236,19],
      ["building",6,34,17], ["tree",7,125,17], ["crates",8,322,14],
      ["building",8,236,13], ["tree",8,50,13], ["tree",9,335,13],
      ["crates",9,190,11], ["building",9,300,12], ["crates",10,250,9],
      ["tree",10,330,12], ["crates",10,20,10], ["building",10,58,12],
      ["tree",11,147,10], ["crates",11,200,8], ["tree",11,329,11],
      ["crates",12,24,8], ["tree",12,132,9], ["building",12,216,10],
      ["crates",13,170,7], ["tree",13,308,7],
      ["pedestrian",1,95,1], ["pedestrian",2,199,1], ["car",2,25,1],
      ["pedestrian",3,125,1], ["car",4,272,1], ["pedestrian",4,62,1],
      ["car",6,168,1], ["pedestrian",6,12,1], ["pedestrian",7,288,1],
      ["car",8,114,1], ["pedestrian",8,161,1], ["pedestrian",9,40,1],
      ["car",10,201,1], ["pedestrian",11,74,1],
      ["pedestrian",12,272,1], ["car",12,345,1], ["pedestrian",13,98,1],
      ["pedestrian",13,224,1], ["car",13,294,1], ["pedestrian",14,9,1]
    ].map(([kind,band,degrees,size],index)=>{
      const distance=(radius(band)+radius(band+1))/2;
      const angle=degrees*Math.PI/180;
      const across=distance*Math.cos(angle)/0.98;
      const along=distance*0.33*Math.sin(angle)/0.32;
      return {kind, distance, size, band, index, x:(along+across)/2, y:(along-across)/2};
    }).sort((a,b)=>(a.x+a.y)-(b.x+b.y));

    function updateSchedule() {
      let wait=80, elapsed=0;
      const ringCount = range==="all" ? edges.length+1 : range==="quality" ? 1 : 7;
      waits=Array.from({length:ringCount},()=>{
        const current=wait;
        wait=Math.min(1000,Math.floor((wait*factor+50)/100));
        return current;
      });
      boundaries=waits.map(ms=>(elapsed+=3*ms));
      const detail = range==="quality"
        ? "This range keeps streamed texture detail."
        : "Texture quality drops in the outer area first. The wave moves inward while FPS stays low and restores nearby detail first as it recovers.";
      const density = population
        ? " Lower ambient density means fewer pedestrians and cars spawn. They return toward the selected density as FPS recovers."
        : "";
      description.textContent=detail+density+" The scene and FPS are simulated.";
    }

    function polygon(points,color) {
      context.beginPath();
      context.moveTo(...points[0]);
      for (const point of points.slice(1)) context.lineTo(...point);
      context.closePath();
      context.fillStyle=color;
      context.fill();
    }

    function ellipse(x,y,rx,ry,color,fill) {
      context.beginPath();
      context.ellipse(x,y,rx,ry,0,0,Math.PI*2);
      if (fill) {
        context.fillStyle=color;
        context.fill();
      } else {
        context.strokeStyle=color;
        context.stroke();
      }
    }

    function player(cx=centerX, cy=centerY, size=1, ambient=false) {
      ellipse(cx+2*size,cy+size,8*size,3*size,"#080f19b0",true);
      const shape=(coords,color)=>polygon(coords.map(([x,y])=>[cx+x*size,cy+y*size]),color);
      shape([[-4,-12],[0,-10],[-2,0],[-5,0]],"#95aab9");
      shape([[0,-12],[4,-12],[5,0],[2,0]],"#718f9f");
      shape([[-5,-20],[-2,-18],[-5,-10],[-7,-11]],"#bacbd5");
      shape([[5,-20],[7,-11],[5,-10],[2,-18]],"#91aab9");
      shape([[-5,-20],[4,-20],[5,-12],[-4,-11]],ambient?"#87b8cb":"#d5e0e6");
      ellipse(cx,cy-24*size,3.3*size,3.7*size,ambient?"#debcab":"#e5edf0",true);
    }

    function box(x,y,w,d,h,z,colors) {
      const corners=[[x-w/2,y-d/2],[x+w/2,y-d/2],[x+w/2,y+d/2],[x-w/2,y+d/2]];
      const base=corners.map(([xx,yy])=>project(xx,yy,z));
      const top=corners.map(([xx,yy])=>project(xx,yy,z+h));
      polygon([top[1],top[2],base[2],base[1]],colors[1]);
      polygon([top[2],top[3],base[3],base[2]],colors[2]);
      polygon(top,colors[0]);
    }

    function car({x,y,index}) {
      const [sx,sy]=project(x,y);
      ellipse(sx,sy+3,12,4,"#090f18aa",true);
      const paint=index%2===0?["#97b6ca","#41637c","#65829a"]:["#e4a488","#8a4b3f","#b97565"];
      box(x,y,17,9,3,0,paint);
      box(x-.5,y,8.2,7.5,3,3,["#adc6d2","#4a6175","#607e91"]);
      for (const offset of [-5,5]) {
        const [wx,wy]=project(x+offset,y+4.6,1);
        ellipse(wx,wy,2.1,1.5,"#0a121a",true);
      }
    }

    function object({kind,x,y,size:s},simplified) {
      const [sx,sy]=project(x,y);
      ellipse(sx,sy+2,s*.55,s*.16,"#090f18aa",true);
      if (kind==="building") {
        const h=s*1.24, w=s*.95, d=s*.85;
        box(x,y,w,d,h,0,simplified?["#74929f","#3f6173","#527789"]:["#9bb6bf","#405d73","#5b7f91"]);
        if (simplified) return;
        box(x,y,s*.47,s*.44,s*.19,h,["#b2c6c9","#577688","#7693a0"]);
        const office=s*.12;
        for (let floor=1;floor<=3;floor++) {
          const z=floor*h/4;
          for (const spot of [-.27,0,.27]) {
            const xx=x+spot*w, yy=y+d/2;
            polygon([project(xx,yy,z),project(xx+office,yy,z),project(xx+office,yy,z+office),project(xx,yy,z+office)],"#bfdbe1");
            const side=x+w/2, row=y+spot*d;
            polygon([project(side,row,z),project(side,row+office,z),project(side,row+office,z+office),project(side,row,z+office)],"#84a9bd");
          }
        }
      } else if (kind==="tree") {
        box(x,y,s*.15,s*.15,s*.63,0,["#ad9379","#674d40","#82654c"]);
        if (simplified) {
          polygon([[sx,sy-s*1.83],[sx+s*.56,sy-s*.57],[sx,sy-s*.41],[sx-s*.56,sy-s*.57]],"#3f8c82");
          polygon([[sx,sy-s*1.83],[sx+s*.56,sy-s*.57],[sx,sy-s*.41]],"#266f70");
          return;
        }
        ellipse(sx+s*.16,sy-s*.92,s*.49,s*.56,"#286e6e",true);
        ellipse(sx-s*.23,sy-s*.91,s*.44,s*.52,"#438d7e",true);
        ellipse(sx,sy-s*1.29,s*.46,s*.56,"#589c85",true);
        ellipse(sx-s*.15,sy-s*1.46,s*.22,s*.22,"#74b399",true);
      } else {
        const colors=simplified?["#a88c63","#694e43","#80664c"]:["#d0aa75","#86604b","#ab8058"];
        box(x,y,s,s*.76,s*.52,0,colors);
        if (simplified) return;
        box(x-s*.08,y,s*.58,s*.56,s*.39,s*.52,colors);
        context.beginPath();
        context.moveTo(...project(x-s*.45,y+s*.38,s*.22));
        context.lineTo(...project(x+s*.45,y+s*.38,s*.22));
        context.strokeStyle="#76563f";
        context.stroke();
      }
    }

    function draw(progress,shown) {
      lastProgress=progress;
      lastFps=shown;
      const rect=canvas.getBoundingClientRect();
      if (!rect.width || !rect.height) return;
      const density=devicePixelRatio || 1;
      const w=Math.round(rect.width*density), h=Math.round(rect.height*density);
      if (canvas.width!==w || canvas.height!==h) {
        canvas.width=w;
        canvas.height=h;
      }
      context.setTransform(1,0,0,1,0,0);
      context.fillStyle="#101c28";
      context.fillRect(0,0,w,h);
      const scale=Math.min(w/width,h/height);
      context.setTransform(scale,0,0,scale,(w-width*scale)/2,(h-height*scale)/2);

      const clock=boundaries.at(-1)*progress;
      const index=boundaries.findIndex(end=>clock<end);
      const band=index<0?waits.length-1:index;
      const start=band?boundaries[band-1]:0;
      const portion=Math.min(1,(clock-start)/(3*waits[band]));
      const r=radius(band)*(1-portion)+radius(band+1)*portion;

      polygon([project(-174,-174),project(174,-174),project(174,174),project(-174,174)],"#142739");
      context.lineWidth=1;
      context.strokeStyle="#233b4e";
      context.beginPath();
      for (let n=-168;n<=168;n+=24) {
        context.moveTo(...project(n,-174)); context.lineTo(...project(n,174));
        context.moveTo(...project(-174,n)); context.lineTo(...project(174,n));
      }
      context.stroke();
      for (let i=0;i<bandNames.length;i++) {
        const ring=radius(i);
        ellipse(centerX,centerY,ring,ring*.33,i<band?"#35736f":"#2b4b5e",false);
      }
      const waveRadius=Math.max(5,r);
      if (range!=="quality") {
        context.lineWidth=9;
        ellipse(centerX,centerY,waveRadius,waveRadius*.33,"#50e4c935",false);
        context.lineWidth=2.5;
        ellipse(centerX,centerY,waveRadius,waveRadius*.33,"#50e4c9",false);
      }
      let simplified=0, pedestrians=0, cars=0, playerDrawn=false;
      for (const prop of scene) {
        if (!playerDrawn && prop.x+prop.y>=0) {
          player();
          playerDrawn=true;
        }
        const passed = range!=="quality" && waveRadius<prop.distance;
        const ambient = prop.kind==="pedestrian" || prop.kind==="car";
        if (ambient && population && (passed || range==="quality") &&
            progress>(range==="quality" ? .2 : .3) && prop.index%3===0) continue;
        if (prop.kind==="pedestrian") {
          player(...project(prop.x,prop.y), .62, true);
          pedestrians++;
        } else if (prop.kind==="car") {
          car(prop);
          cars++;
        } else {
          if (passed) simplified++;
          if (passed && range==="all" && progress>.88 && prop.kind==="crates" && prop.index%4===0) continue;
          object(prop,passed);
        }
      }
      if (!playerDrawn) player();
      canvas.dataset.pedestrians=String(pedestrians);
      canvas.dataset.cars=String(cars);

      const labelSize=Math.max(13,10*density/scale);
      context.font="600 "+labelSize+"px Segoe UI, sans-serif";
      context.lineWidth=1;
      for (const marker of markers) {
        const ring=radius(edges.indexOf(marker.distance)+1);
        const x=centerX+ring*Math.cos(marker.angle), y=centerY+ring*.33*Math.sin(marker.angle);
        const endX=marker.labelX+(marker.align==="left"?-5:5);
        context.beginPath();
        context.moveTo(x,y);
        context.lineTo(endX,marker.labelY-4);
        context.strokeStyle="#9eb9c288";
        context.stroke();
        context.textAlign=marker.align;
        context.strokeStyle="#101c28";
        context.lineWidth=3;
        context.strokeText(format(marker.distance),marker.labelX,marker.labelY);
        context.lineWidth=1;
        context.fillStyle="#c0d2df";
        context.fillText(format(marker.distance),marker.labelX,marker.labelY);
      }
      context.textAlign="left";

      const initial=startingFps();
      const hue=Math.min(138,Math.round(138*(shown-initial)/(target-initial)));
      context.fillStyle="#101924";
      context.fillRect(18,13,179,52);
      context.fillStyle="hsl("+hue+" 92% 66%)";
      context.font="600 "+Math.max(22,12*density/scale)+"px Consolas, monospace";
      context.fillText(shown+" / "+target+" FPS",29,48);
      context.fillStyle="#c0cedd";
      context.font=Math.max(12,8*density/scale)+"px Segoe UI, sans-serif";
      context.fillText("SIMULATED",29,29);

      const angle=-Math.PI/4;
      const x=centerX+waveRadius*Math.cos(angle), y=centerY+waveRadius*.33*Math.sin(angle);
      context.beginPath();
      context.moveTo(x,y);
      context.lineTo(495,58);
      context.lineTo(610,58);
      context.lineWidth=1;
      context.strokeStyle="#50e4c980";
      context.stroke();
      ellipse(x,y,2.4,2.4,"#50e4c9",true);
      context.fillStyle="#adf5e8";
      context.font="600 "+labelSize+"px Segoe UI, sans-serif";
      context.textAlign="right";
      context.fillText(range==="quality" ? "Full texture range" : bandNames[band]+" units",610,49);
      context.textAlign="left";
  
      if (canvas.dataset.band!==String(band) || canvas.dataset.factor!==String(factor)) {
        bandLabel.textContent=range==="quality" ? "Full texture detail" : "Texture detail band · "+bandNames[band];
        canvas.dataset.band=String(band);
        canvas.dataset.factor=String(factor);
      }
      canvas.dataset.exampleFps=String(shown);
      canvas.dataset.fpsHue=String(hue);
      canvas.dataset.simplifiedObjects=String(simplified);
    }

    function replay(animate = !reduceMotion.matches) {
      cancelAnimationFrame(request);
      if (!active) return;
      const initial=startingFps();
      draw(0,initial);
      if (!animate) {
        return;
      }
      const start=performance.now();
      const travelTime=Math.max(2200,boundaries.at(-1)/3);
      const peakRiseTime=350;
      const recoveryStart=travelTime+peakRiseTime+600;
      const recoveryTime=1800;
      const peak=target+Math.max(2,Math.round(target*.2));
      const recoveredPosition=0;
      function frame(now) {
        if (!active) return;
        const elapsed=Math.max(0,now-start);
        if (elapsed<travelTime) {
          const progress=elapsed/travelTime;
          draw(progress,initial+Math.round((target-1-initial)*progress));
        } else if (elapsed<recoveryStart) {
          const progress=Math.min(1,(elapsed-travelTime)/peakRiseTime);
          draw(1,target-1+Math.round((peak-target+1)*progress));
        } else {
          const progress=Math.min(1,(elapsed-recoveryStart)/recoveryTime);
          const eased=1-(1-progress)**2;
          draw(1+(recoveredPosition-1)*eased,peak+Math.round((target-peak)*eased));
        }
        if (elapsed<recoveryStart+recoveryTime) request=requestAnimationFrame(frame);
      }
      request=requestAnimationFrame(frame);
    }

    document.getElementById(id+"Replay").addEventListener("click",()=>replay(true));
    new ResizeObserver(()=>{if(active) draw(lastProgress,lastFps);}).observe(canvas);
    return {
      update(value,visible,fps,adjustPopulation=false,textureRange="all") {
        const next=Number(value)||120;
        const nextTarget=Math.max(10,Math.min(240,Number(fps)||30));
        if (!visible) {
          active=false;
          cancelAnimationFrame(request);
          return;
        }
        if (active && next===factor && nextTarget===target && population===adjustPopulation && range===textureRange) return;
        active=true; factor=next; target=nextTarget; population=adjustPopulation; range=textureRange;
        updateSchedule();
        replay();
      }
    };
  }
  window.YaoSqueezerCurve = makeCurve("sqCurve");
  window.YaoPolarisSqueezerCurve = makeCurve("polSqCurve");
})();

