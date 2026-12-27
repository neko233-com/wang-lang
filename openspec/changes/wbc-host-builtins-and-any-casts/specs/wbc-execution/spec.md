## ADDED Requirements

### Requirement: WBC host builtin parity for Net/HTTP/WebSocket/Sync
WBC execution MUST route `Net.TcpSendWindow`, `Http.Get/Post`, `Net.HttpFetch`, `Http.Serve`, `Websocket*` and all `Sys.Sync*` operations through the same canonical runtime semantics as the VM. WBC `Http.Serve` MUST resolve the named handler from the loaded program and serve single-connection HTTP responses; missing program context or unknown handlers MUST fail explicitly. Checked send windows MUST use the same range and synchronous send checks as VM.

#### Scenario: VM/WBC Net/HTTP parity
- **WHEN** VM and WBC run a loopback TCP send-window example, HTTP client/fetch against a local server, or an HTTP serve handler
- **THEN** outputs and responses match; invalid WebSocket handles and invalid casts fail with the same diagnostics

### Requirement: Exact WBC dynamic any scalar casts
WBC lowering MUST support casts from `any` to every integer width and sign, `bool`, `float32`, `float64` and `string`. Runtime MUST validate the dynamic value using the same recovery rules as VM: exact integer width/sign fit, strict bool, exact float32 representation and string type; failures MUST report `cannot cast `any` holding ...`.

#### Scenario: Dynamic Channel.TryReceive scalar casts
- **WHEN** `Channel<T>.TryReceive()` values are cast to integer/bool/float/string targets
- **THEN** matching VM values succeed and mismatches/overflows fail on both VM and WBC with the same diagnostic
