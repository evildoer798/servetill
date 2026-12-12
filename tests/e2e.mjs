import { spawn } from 'node:child_process'
import { createServer } from 'node:net'
import { test } from 'node:test'
import { once } from 'node:events'
import { resolve } from 'node:path'
import { setTimeout as delay } from 'node:timers/promises'
import assert from 'node:assert/strict'

const host = '127.0.0.1'
const cwd = new URL('./fixture/', import.meta.url)
const reference = process.env.REFERENCE_CLI
const binary = resolve(process.argv[2] || 'target/release/servetill')
const fixture = 'node fixture.mjs '
const url = p => 'http://' + host + ':' + p

async function listen(port = 0) {
  const server = createServer(socket => socket.destroy())
  server.listen(port, host)
  await once(server, 'listening')
  return server
}

async function freePort() {
  const s = await listen()
  const port = s.address().port
  await new Promise(done => s.close(done))
  return port
}

async function released(ports) {
  for (const port of ports) {
    for (let n = 0; ; n++) {
      try {
        const s = await listen(port)
        await new Promise(done => s.close(done))
        break
      } catch (e) {
        if (e.code !== 'EADDRINUSE' || n === 20) throw e
        await delay(50)
      }
    }
  }
}

async function run(args, ports, code = 0, pattern = /verified/, interrupt = false) {
  const child = spawn(reference ? process.execPath : binary,
    [...(reference ? [resolve(reference)] : []), ...args.map(String)], {
      cwd, timeout: 12000, windowsHide: true,
      env: { ...process.env, WAIT_ON_TIMEOUT: '6000', WAIT_ON_INTERVAL: '80',
        FIXTURE_PORT: String(ports[0]), NO_PROXY: host, no_proxy: host }
    })
  let output = ''
  for (const stream of [child.stdout, child.stderr]) stream.on('data', chunk => {
    output += chunk
    if (interrupt && output.includes('running tests')) {
      interrupt = false
      child.kill('SIGINT')
    }
  })
  const [result] = await once(child, 'close')
  assert.equal(result, code, output)
  assert.match(output, pattern)
  await released(ports)
  return output
}

test('retry HEAD after 503 before running tests', async () => {
  const p = await freePort()
  await run([fixture+'serve '+p, url(p)+'/slow', fixture+'verify '+p], [p])
})
test('GET with expected 403', async () => {
  const p = await freePort()
  await run(['--expect',403, fixture+'serve '+p, 'http-get://'+host+':'+p+'/private', fixture+'verify '+p], [p])
})
test('npm shorthand', async () => {
  const p = await freePort()
  await run([p], [p])
})
test('ordered services and reverse cleanup', async () => {
  const [p,q] = await Promise.all([freePort(),freePort()])
  await run([fixture+'serve '+p,p,fixture+'serve '+q+' '+p,q,fixture+'verify '+p+' '+q], [p,q])
})
test('failing tests and nested server process', async () => {
  const p = await freePort()
  await run([fixture+'child '+p,p,fixture+'exit 7'], [p], reference ? 1 : 7, /listening/)
})

if (!reference) {
  test('multi-target HTTP and TCP', async () => {
    const p = await freePort()
    await run(['--guard',fixture+'serve '+p,'tcp:'+host+':'+p+'|'+p,fixture+'verify '+p], [p])
  })
  test('timeout includes last status, skips tests', async () => {
    const p = await freePort()
    const log = await run(['--timeout',2000,fixture+'serve '+p,url(p)+'/always503','echo SHOULD_NOT_RUN'], [p],124,/HTTP 503/)
    assert.doesNotMatch(log,/SHOULD_NOT_RUN/)
  })
  test('readiness deadline interrupts an unresponsive server', async () => {
    const p = await freePort()
    await run(['--timeout',1000,fixture+'serve '+p,url(p)+'/hang',fixture+'exit 0'], [p],124,/service 1 timed out/)
  })
  test('test deadline terminates the test tree', async () => {
    const [p,q] = await Promise.all([freePort(),freePort()])
    await run(['--test-timeout',1000,fixture+'serve '+p,p,fixture+'child '+q], [p,q],124,new RegExp('listening '+q))
  })
  test('early exit skips tests', async () => {
    const p = await freePort()
    await run([fixture+'exit 9',p,fixture+'exit 0'], [p],1,/exited unexpectedly/)
  })
  test('server failure during tests aborts the run', async () => {
    const p = await freePort()
    await run([fixture+'serve '+p,url(p)+'/die',fixture+'sleep'], [p],1,/exited unexpectedly/)
  })
  test('guard protects an existing listener', async () => {
    const s = await listen()
    try {
      await run(['--guard',fixture+'exit 0',s.address().port,fixture+'exit 0'], [],1,/already in use/)
      assert.ok(s.listening)
    } finally { s.close() }
  })
  test('SIGINT cleans up', {skip:process.platform==='win32'}, async () => {
    const p = await freePort()
    await run([fixture+'child '+p,p,fixture+'sleep'], [p],130,/interrupted/,true)
  })
}
