import { NextRequest, NextResponse } from "next/server";
import { allowsPrivateDashboard, isLoopbackHost } from "./lib/private-access.mjs";

export function proxy(request: NextRequest) {
  if (process.env.SMARTHOME_API_SOURCE !== "tuya_local") return NextResponse.next();
  if (!isLoopbackHost(request.nextUrl.hostname)) {
    return new NextResponse("Live dashboard is restricted to this computer.\n", {
      status: 403,
      headers: { "Cache-Control": "no-store" },
    });
  }
  if (
    allowsPrivateDashboard(
      request.headers.get("authorization"),
      process.env.SMARTHOME_DASHBOARD_USER || "",
      process.env.SMARTHOME_DASHBOARD_PASSWORD || "",
    )
  ) return NextResponse.next();
  return new NextResponse("Private dashboard authentication required.\n", {
    status: 401,
    headers: { "WWW-Authenticate": 'Basic realm="MySmartHome private dashboard", charset="UTF-8"', "Cache-Control": "no-store" },
  });
}

export const config = { matcher: ["/", "/sessions"] };
