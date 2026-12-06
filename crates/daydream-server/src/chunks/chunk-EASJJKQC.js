// Built from web/src by `npm run build` in web/. Do not edit. Licenses: /notices.txt
var s=Array.from({length:7},(n,e)=>`Desc ${e}`),i=70;function l(n){let e=n.replace(/\r/g,"").split(`
`).map(t=>t.replace(/\s+$/,"").slice(0,i));for(;e.length&&!e.at(-1).trim();)e.pop();return s.map((t,r)=>e[r]??"")}var o=n=>l(n.join(`
`)).join(`
`).replace(/\n+$/,"");function c(n){let e=n.replace(/\r/g,"").replace(/\s+$/,"").split(`
`);if(e.length>s.length)return`A description has at most ${s.length} lines.`;let t=e.findIndex(r=>r.replace(/\s+$/,"").length>i);return t<0?"":`Line ${t+1} is over ${i} letters.`}export{s as a,i as b,l as c,o as d,c as e};
