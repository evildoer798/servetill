# servetill

[下载](https://github.com/evildoer798/servetill/releases/latest) · [English](README.md) · [测试记录](https://github.com/evildoer798/servetill/actions) · [MIT](LICENSE)

用一条命令启动服务、等待就绪、运行测试、回收进程。这个项目用 Rust 独立重写了 [start-server-and-test](https://github.com/bahmutov/start-server-and-test) 的核心命令行功能。

## 试一下

用 Node.js 和 npm 即可复现[从 503 到 200 的演示](examples/first-response)。查看两次就绪检查失败后测试何时开始，再验证原端口能否重新使用。

从发布页下载适合自己系统的压缩包，解压后把程序放到 PATH。Windows x64 选 `windows-msvc.zip`，Linux 按架构选带 `linux-gnu` 的包，苹果芯片选 `aarch64-apple-darwin`，Intel Mac 选 `x86_64-apple-darwin`。压缩包未签名，可用 SHA256SUMS 校验。

在装有 Python 3 和 curl 的机器上试跑。部分系统需要把 python 换成 python3。Windows PowerShell 在当前目录运行时用 `.\servetill.exe`。

```sh
servetill --guard "python -m http.server 8000 --bind 127.0.0.1" 8000 "curl -fsSI http://127.0.0.1:8000/"
```

看到 HTTP 响应头后，服务退出，端口释放。程序本身不依赖 Node.js，所调用的命令需要自行安装。

## 用在前端项目里

```sh
servetill --guard dev 5173 test:e2e
```

如果当前 package.json 定义了对应脚本，程序会先检查本机 5173 端口，再启动 `npm run dev`。等到 HEAD 请求返回 200，才执行 `npm run test:e2e`。这样可以避免测试跑在上次遗留的服务上。

前后端分开启动时，按顺序写多组命令和就绪条件。

```sh
servetill --timeout 30000 --test-timeout 120000 "cargo run --bin api" http-get://127.0.0.1:8080/health dev 5173 test:e2e
```

每个服务最多等 30 秒，测试最多跑两分钟。测试结束、超时、服务意外退出或手动中断时，程序按逆序清理进程。

## 用法和边界

- 单服务写成 `servetill [启动命令] 就绪条件 [测试命令]`。省略的命令默认用 `npm start` 和 `npm test`。带空格的每条命令要单独加引号。用 `--no-scripts` 跳过 package.json。
- 端口默认请求 127.0.0.1，HTTP 和 HTTPS 默认用 HEAD。也可用 `http-get://`、`https-get://` 或 `tcp:127.0.0.1:5432`。用引号包住 `"8080|8081"` 可同时等多个条件，每个至少成功一次。
- `--expect 403` 指定期望状态码。默认等待 300000 毫秒，每次失败后隔 250 毫秒重试。支持 WAIT_ON_TIMEOUT 和 WAIT_ON_INTERVAL，命令行参数优先。
- 测试退出码原样返回。工具自身的错误码为 1（运行失败）、2（参数错误）、124（超时）和 130（中断）。诊断写入标准错误。
- 只在可信项目中执行可信命令。Windows 使用 cmd.exe，Unix 使用 /bin/sh。程序强制停止作业对象或进程组，不适合需要持久化写入或自行脱离进程组的服务。Unix 下强制杀死工具本身可能遗留子进程。
- `--guard` 只检查本机回环端口，无法阻止检查后发生的端口争用。HTTP 直连，不跟随重定向，不提供代理参数或跳过证书验证的选项。详见[对照记录](COMPARISON.md)。

在源码目录用稳定版 Rust、C 工具链和 CMake 执行 `cargo install --locked --path .`。更多选项见 `servetill --help`。
