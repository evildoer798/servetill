// A deterministic demo for Node 22+. No packages, installs or internet needed.
import { createServer } from 'node:http'
import assert from 'node:assert/strict'

const host = '127.0.0.1'
const port = 5173
switch (process.argv[2]) {
  case 'serve': {
    let checks = 0
    createServer((req, res) => {
      if (req.method === 'HEAD') checks++
      const status = checks >= 3 ? 200 : 503
      console.log(req.method, '/', status)
      res.writeHead(status).end(status === 200 ? 'ready' : 'warming up')
    }).listen(port, host)
    break
  }
  case 'test': {
    const response = await fetch('http://' + host + ':' + port)
    assert.equal(response.status, 200)
    assert.equal(await response.text(), 'ready')
    console.log('PASS  /  homepage')
    break
  }
  case 'rebind': {
    const server = createServer()
    server.listen(port, host, () => {
      console.log('Port 5173 is free')
      server.close()
    })
    break
  }
  default: throw new Error('Use serve, test or rebind')
}
