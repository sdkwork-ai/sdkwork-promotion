import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { BrowserRouter } from "react-router-dom";
import type { PromotionAppSdkClient } from "@sdkwork/promotion-sdk-ports";
import { createClient } from "@sdkwork/promotion-app-sdk";
import {
  configureSdkworkPromotionAppServiceProvider,
  configureSdkworkPromotionSessionTokenProvider,
  createSdkworkPromotionAppService,
  getSdkworkPromotionSessionTokens,
} from "@sdkwork/promotion-service";
import { PromotionAppShell } from "@sdkwork/promotion-pc-shell";

// 会话 token 的 localStorage 键名
const PROMOTION_SESSION_STORAGE_KEYS = {
  accessToken: "sdkwork.promotion.accessToken",
  authToken: "sdkwork.promotion.authToken",
  refreshToken: "sdkwork.promotion.refreshToken",
} as const;

// 配置会话 token 提供者：从 localStorage 读取，未配置时返回匿名
configureSdkworkPromotionSessionTokenProvider(() => {
  if (typeof window === "undefined") {
    return {};
  }
  try {
    const accessToken = window.localStorage.getItem(PROMOTION_SESSION_STORAGE_KEYS.accessToken) ?? undefined;
    const authToken = window.localStorage.getItem(PROMOTION_SESSION_STORAGE_KEYS.authToken) ?? undefined;
    const refreshToken = window.localStorage.getItem(PROMOTION_SESSION_STORAGE_KEYS.refreshToken) ?? undefined;
    return { accessToken, authToken, refreshToken };
  } catch {
    // localStorage 不可用（隐私模式等）时降级为匿名会话
    return {};
  }
});

// 读取 promotion app API 的浏览器可达根地址。生成 SDK 会自行追加
// `/app/v3/api` 前缀，因此这里保持同源相对根地址（空字符串）即可。
const PROMOTION_APP_API_BASE_URL = "";

/**
 * 应用服务提供者：使用生成的 `@sdkwork/promotion-app-sdk` 客户端，而不是手写
 * fetch（SDK_SPEC / APP_SDK_INTEGRATION_SPEC 要求通过生成 SDK 访问 app-api）。
 *
 * 生成客户端在构造时快照 token，因此每次取服务时按当前会话重新创建客户端，
 * 保证登录态变化后请求立即携带最新凭据。
 */
configureSdkworkPromotionAppServiceProvider(() => {
  const tokens = getSdkworkPromotionSessionTokens();
  const client = createClient({
    baseUrl: PROMOTION_APP_API_BASE_URL,
    ...(tokens.accessToken ? { accessToken: tokens.accessToken } : {}),
    ...(tokens.authToken ? { authToken: tokens.authToken } : {}),
  });
  return createSdkworkPromotionAppService({
    appClient: {
      commerce: { promotions: client.promotions },
    } as unknown as PromotionAppSdkClient,
  });
});

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <BrowserRouter>
      <PromotionAppShell />
    </BrowserRouter>
  </StrictMode>,
);
