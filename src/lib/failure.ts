// 流式失败标记（2026-11-04）：后端在已生成正文末尾追加 `〔失败原因〕xxx`。
// 正文里要剥掉它，界面单独用红色小字显示。
//
// 2026-12-07：实现搬到 `messageBubbles.js`（桌面与手机端共用），这里只 re-export。
export { FAIL_MARK, failureOf, stripFailure } from "./messageBubbles.js";
