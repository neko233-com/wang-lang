## ADDED Requirements

### Requirement: Drain after a concurrent close

通道示例 MUST 在观察关闭后确认队列已经排空。单次非阻塞空读不能证明紧随其后的关闭操作没有附带新消息。

#### Scenario: Close between an empty poll and the state check

- **WHEN** 消费者在空读之后、读取关闭状态之前遇到生产者写入 0 到 4 并关闭通道
- **THEN** VM 与 WBC 均输出 `total=10 completed=true`，所有元素恰好处理一次。
