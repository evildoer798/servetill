import { createServer } from 'node:http'
import { spawn } from 'node:child_process'
import assert from 'node:assert/strict'

const [mode, arg, ...rest] = process.argv.slice(2)
const port = Number(arg || process.env.FIXTURE_PORT)
const host = '127.0.0.1'
const url = p => 'http://' + host + ':' + p

// Bound even if a broken supervisor leaves this fixture behind.
setTimeout(() => process.exit(66), 15000).unref()
if (mode === 'child') {
  spawn(process.execPath, ['fixture.mjs', 'serve', arg], { stdio: 'inherit' })
} else if (mode === 'serve') {
  let probes = 0
  let ready = false
  if (rest.length) assert.equal((await fetch(url(rest[0]) + '/verify')).status, 200)
  createServer((req, res) => {
    if (req.url === '/hang') return
    if (req.url === '/verify') {
      res.writeHead(ready ? 200 : 503).end()
      return
    }
    if (req.url === '/private') {
      ready = req.method === 'GET'
      res.writeHead(ready ? 403 : 405).end()
      return
    }
    if (req.url === '/always503') return res.writeHead(503).end()
    if (req.url === '/die') setTimeout(() => process.exit(8), 300)
    ready = req.method === 'HEAD' && (req.url !== '/slow' || ++probes >= 2)
    res.writeHead(ready ? 200 : 503).end()
  }).listen(port, host, () => console.log('listening', port))
} else if (mode === 'verify') {
  for (const p of [port, ...rest]) {
    assert.equal((await fetch(url(p) + '/verify')).status, 200)
  }
  console.log('verified')
} else if (mode === 'sleep') {
  setTimeout(() => {}, 10000)
} else if (mode === 'exit') {
  process.exit(port)
} else {
  throw new Error('invalid fixture mode')
}
