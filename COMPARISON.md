# Compatibility notes

The reference is [start-server-and-test 3.0.13](https://www.npmjs.com/package/start-server-and-test/v/3.0.13). Its [argument handling](https://github.com/bahmutov/start-server-and-test/blob/2fb387ea14f59897ab8f6c907252f7eb2ba38daf/src/utils.js) and [service lifecycle](https://github.com/bahmutov/start-server-and-test/blob/2fb387ea14f59897ab8f6c907252f7eb2ba38daf/src/index.js) informed the behavior. [A two-service application](https://github.com/bahmutov/start-two-servers-example) illustrates the workflow.

Both CLIs were exercised on Windows x64 with Node 24.14.1 using the same loopback fixtures. Each case checks that the ports can be rebound after the command returns.

| Shared scenario | npm CLI | servetill |
| --- | --- | --- |
| HEAD returns 503, then 200 | pass | pass |
| GET must return 403 | pass | pass |
| Bare port resolves npm start and test | pass | pass |
| Service B verifies A before listening | pass | pass |
| Nested server, test exits 7 | exit 1 | exit 7 |

To reproduce, build the release binary and run `node tests/e2e.mjs` at the repository root. To run only the shared cases against upstream, set `REFERENCE_CLI` to the absolute path of an independently installed `start-server-and-test/src/bin/start.js` before running the same command. The fixtures use a six-second readiness limit and an 80 ms retry delay for both tools.

The Rust suite also checks timeouts, early failure, port conflicts, HTTP plus TCP checks, interruption and cleanup. The two implementations differ in polling defaults, failure codes, TLS and proxy options, redirect handling and process termination. These checks demonstrate specific behavior and do not measure performance or establish full compatibility.
