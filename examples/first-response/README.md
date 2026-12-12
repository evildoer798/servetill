# First response

With Node.js 22+ and npm, run these commands from this directory with servetill on PATH.
No npm install is needed. Port 5173 must be free.

```sh
servetill --guard dev 5173 test:e2e
node demo.mjs rebind
```

The server deliberately replies 503 to the first two HEAD requests. On the third it switches to 200. The test verifies both the status and response body. The second command briefly binds the same address again to verify that the port is free after teardown.
