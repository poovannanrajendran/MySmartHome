function equalSecret(actual, expected) {
  let mismatch = actual.length ^ expected.length;
  const size = Math.max(actual.length, expected.length);
  for (let i = 0; i < size; i++) {
    mismatch |= (actual.charCodeAt(i) || 0) ^ (expected.charCodeAt(i) || 0);
  }
  return mismatch === 0;
}

export function isLoopbackHost(hostname) {
  return ["localhost", "127.0.0.1", "[::1]", "::1"].includes(hostname.toLowerCase());
}

export function allowsPrivateDashboard(authorization, expectedUser, expectedPassword) {
  if (!expectedUser || !expectedPassword || !authorization?.startsWith("Basic ")) return false;
  try {
    const bytes = Uint8Array.from(atob(authorization.slice(6)), (character) => character.charCodeAt(0));
    const decoded = new TextDecoder().decode(bytes);
    const separator = decoded.indexOf(":");
    return separator >= 0 &&
      equalSecret(decoded.slice(0, separator), expectedUser) &&
      equalSecret(decoded.slice(separator + 1), expectedPassword);
  } catch {
    return false;
  }
}
