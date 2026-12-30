'use strict';
// In a compact type 1 relocation, bit 21 of the addend was set for
// the pointer observed 0x400000 below its target on DEV 3.1.
// Use full type 0 entries instead. Preserve the compressed runs after them.
const fs=require('node:fs'), assert=require('node:assert/strict');
const [src,dest]=process.argv.slice(2);
const b=fs.readFileSync(src), u=p=>b.readUInt32LE(p);
assert.equal(u(28),52);assert.equal(b.readUInt16LE(44),4);
assert.equal(b.readUInt16LE(42),32);
const parts=[b.subarray(0,u(120))];
let length=parts[0].length;
for(const h of [116,148]){
  assert.equal(u(h),0x60000000);assert.equal(u(h+20),0);
  const start=u(h+4),end=start+u(h+16),align=u(h+28);
  assert.equal(align,16);
  const pad=(align-length%align)%align;
  parts.push(Buffer.alloc(pad)); length+=pad;
  b.writeUInt32LE(length,h+4);
  let p=start,chunk=p,count=0,expanded=0;
  while(p<end){
    const x=u(p),t=x&15;
    assert(t<=9);
    count++;
    if(t===1 && b.readInt32LE(p+4)<0){
      const y=u(p+4), add=y>>>10,off=(x>>>20)|((y&1023)<<12);
      const full=Buffer.alloc(12);
      assert([0x201,0x2f01,0x3001].includes(x&0xfffff));
      full.writeUInt32LE(x&0xffff0);
      full.writeUInt32LE(add,4); full.writeUInt32LE(off,8);
      parts.push(b.subarray(chunk,p),full);
      console.log('expand',off.toString(16),add.toString(16),x>>>8&255);
      chunk=p+8; expanded++;
    }
    p+=t===0?12:t<=3?8:4;
  }
  assert.equal(p,end);
  parts.push(b.subarray(chunk,end));
  const size=end-start+expanded*4;
  b.writeUInt32LE(size,h+16); length+=size;
  console.log({count,expanded,size});
  if(h===148)assert.equal(end,b.length);
}
const out=Buffer.concat(parts);
assert.equal(out.length,length);
fs.writeFileSync(dest,out);
