import { spawn } from 'node:child_process'
import { createServer } from 'node:net'
import { once } from 'node:events'
import { resolve } from 'node:path'
import assert from 'node:assert/strict'

assert.ok(process.env.REFERENCE_CLI, 'Set REFERENCE_CLI to the upstream start.js path')
const original = resolve(process.env.REFERENCE_CLI)
const rust = resolve(process.argv[2] || 'target/release/servetill')
const timings = {npm:[],rust:[]}
async function measure(tool) {
  const s = createServer()
  s.listen(0,'127.0.0.1')
  await once(s,'listening')
  const p = String(s.address().port)
  await new Promise(done => s.close(done))
  const args = ['node fixture.mjs serve '+p,p,'node fixture.mjs verify '+p]
  const env = {...process.env, WAIT_ON_TIMEOUT:'6000',WAIT_ON_INTERVAL:'80',NO_PROXY:'127.0.0.1'}
  const start = performance.now()
  const proc = spawn(tool === 'rust' ? rust : process.execPath, tool === 'rust' ? args : [original,...args],{env,cwd:'tests/fixture',timeout:12000,windowsHide:true})
  let log = ''
  for (const pipe of [proc.stdout,proc.stderr]) pipe.on('data',b=>log+=b)
  const [code] = await once(proc,'close')
  const ms = Math.round(performance.now()-start)
  assert.equal(code,0,log)
  assert.match(log,/verified/)
  s.listen(Number(p),'127.0.0.1')
  await once(s,'listening')
  await new Promise(done=>s.close(done))
  return ms
}
for (let i=0; i<=10; i++) {
  for (const tool of i%2?['npm','rust']:['rust','npm']) {
    const ms = await measure(tool)
    if (i) timings[tool].push(ms)
  }
}
console.log(timings)
for(const [tool,values] of Object.entries(timings)) {
  const a=values.toSorted((a,b)=>a-b)
  console.log(tool,'median',(a[4]+a[5])/2)
}
