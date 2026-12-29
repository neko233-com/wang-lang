# Checked WBC TCP readiness

This is a cooperative WBC-only I/O stage. It uses the already locked MIT-licensed `mio` 1.2.6, now an exact direct dependency, to extend the same WBC event service with an OS readiness poll and control Waker. No per-socket/per-await worker or timer thread is created. Mac arm64 actual is verified; Linux/Windows, source VM and stock native parity are separate gates.

The coordinator opens a literal IPv4 nonblocking socket using the existing `Net.TryTcpOpenStart` and `Net.TryTcpOpenFinish` operations, and closes it with `Net.TryClose`. These operations have exact WBC register forms, but remain coordinator operations in this stage; arbitrary legacy network operations cannot run on a cooperative worker.

`Net.MonotonicMs() -> int64` is process monotonic elapsed milliseconds, not wall time. `Net.TcpAwaitReady(socket:int64, interest:int32, deadline:int64, token:CancellationToken) -> Task<int32>` registers one advisory wait for a live socket, using an absolute monotonic deadline no more than 60 seconds ahead. Await the Task to park the coroutine. For an already expired valid deadline the result is timeout. The checked `TaskOutcome.Cancelled()` variant indicates cancellation; `TaskOutcome.Failed()` indicates task failure; `Ready(status)` contains an exact int32 status:

| API | Value | Meaning |
|---|---:|---|
| `Net.ReadyRead()` | 1 | readable interest/result bit |
| `Net.ReadyWrite()` | 2 | writable interest/result bit |
| `Net.ReadyHangup()` | 4 | peer direction closed advisory bit |
| `Net.ReadyError()` | 8 | OS readiness error advisory bit |
| `Net.ReadyTimeout()` | 0 | absolute deadline elapsed |
| `Net.ReadyClosed()` | -1 | logical socket was closed |
| `Net.ReadyFailure()` | -2 | OS registration/poll failed |

Positive status bits may coexist. A pending connect admits write interest only and uses the earlier connect/readiness deadline. Duplicate, foreign, stale, blocking sockets, invalid interests and expired/invalid tokens are rejected before registration. The exact local archive must declare Net and, for readiness Tasks, Task capabilities. Old readers reject the new append-only builtin IDs 878–883.

The VM registry generates disjoint, nonreused socket identifiers per root. A separate short-held per-root socket domain and per-socket state serialize exact nonblocking operations. The coroutine worker never acquires the legacy registry lock (which can be held by a blocking adapter). The shared stream is the same owning OS socket, not a duplicated descriptor; one clone exists only for the active readiness registration. Same-direction operations while a registration is armed are refused. Close retires the index and deregisters the held clone before releasing the original custody; the waiting task resolves once. Timeout/cancellation removes the registration and drops the held clone. There is no descriptor reuse inference or generic erased-host callback.

Cooperative workers can call exact `Net.TryTcpSendWindow` and `Net.TryTcpRecvInto` with a bounded bytes window on a live nonblocking socket. These return positive bytes, zero EOF where applicable, -1 would-block, or -2 error; they do not internally wait or replay data. Use verified readiness before another attempt. The current source/native backends explicitly do not claim the newly introduced readiness Task. Existing ordinary TCP APIs remain usable outside the cooperative lane. General coroutine-owned bytes across suspension, coroutine-local TLS/model state and connect/close admission within that state are next contracts, not implied here.

Exact final Mac compiler `c41f70dc8da4d9a4049cfa65264d08faf47ed4f84ed7658d9164a2d98f661d88`, CWANG=0, strict fixture ownership0, complete WBC archive four lowered/zero AOT-only:

* Independent real loopback peer: all 128 requests arrived before any response, all 128 readiness registrations armed, at least 128 actual WBC suspensions, 128 responses, zero remaining registrations. Actual four distinct worker IDs and peak four active workers; whole test process sampled peak eight OS threads (18 samples, including event, peer and harness). The observed initial registry-contention red (96/128 starts) was fixed by the independent socket domain, not by adding threads or retries.
* Actual timeout/cancellation/close/duplicate/blocking/stale/foreign/wrong-interest/null-token controls 1/1, exact previous indexed 128-timer scheduler 1/1 and existing source TCP partial window 1/1.
* This is a bounded loopback correctness/concurrency proof, not a sustained server QPS or million-coroutine memory benchmark. No paid or public LLM requests.
