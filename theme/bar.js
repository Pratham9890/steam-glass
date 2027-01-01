// Test only: one bar that bends what scrolls below it in the library.
(()=>{for(const i of['sg-bar','sg-svg'])document.getElementById(i)?.remove();
const w=520,h=64,r=32,E=26,bend=34,c=document.createElement('canvas');c.width=w;c.height=h;const x=c.getContext('2d'),im=x.createImageData(w,h);
for(let j=0;j<h;j++)for(let i=0;i<w;i++){const px=i+.5-w/2,py=j+.5-h/2,qx=Math.abs(px)-(w/2-r),qy=Math.abs(py)-(h/2-r);let d,nx=0,ny=0;
if(qx>0&&qy>0){const l=Math.hypot(qx,qy)||1;d=l-r;nx=Math.sign(px)*qx/l;ny=Math.sign(py)*qy/l}else if(qx>qy){d=qx-r;nx=Math.sign(px)}else{d=qy-r;ny=Math.sign(py)}
const u=1-Math.min(Math.max(-d/E,0),1),k=1-Math.sqrt(Math.max(1-u*u,0)),o=(j*w+i)*4;im.data[o]=127.5-nx*k*127;im.data[o+1]=127.5-ny*k*127;im.data[o+2]=128;im.data[o+3]=255}
x.putImageData(im,0,0);
document.body.insertAdjacentHTML('beforeend',`<svg id="sg-svg" width="0" height="0" style="position:absolute"><filter id="sg-lens" x="0" y="0" width="${w}" height="${h}" filterUnits="userSpaceOnUse" primitiveUnits="userSpaceOnUse" color-interpolation-filters="sRGB"><feImage href="${c.toDataURL()}" width="${w}" height="${h}" result="m"/><feGaussianBlur in="SourceGraphic" stdDeviation="1" result="b"/><feDisplacementMap in="b" in2="m" scale="${bend*2}" xChannelSelector="R" yChannelSelector="G"/></filter></svg><div id="sg-bar" style="position:fixed;left:560px;bottom:150px;width:${w}px;height:${h}px;border-radius:${r}px;z-index:99;backdrop-filter:url(#sg-lens);box-shadow:inset 0 0 0 1px rgba(255,255,255,.35),0 8px 24px rgba(0,0,0,.4);pointer-events:none"></div>`);
return 'bar '+CSS.supports('backdrop-filter','url(#a)')})()
