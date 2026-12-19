import type { MessageKey } from "./i18n/messages";

const EXACT: Record<string, MessageKey> = {
  "Gamma ramp control is available on Windows via SetDeviceGammaRamp. This build is using the development stub.":
    "backend.gammaStub",
  "NVAPI is loaded dynamically on Windows. Unavailable in this environment.": "backend.nvidiaStub",
  "AMD ADL is loaded dynamically on Windows. Unavailable in this environment.": "backend.adlStub",
  "AMD ADLX is probed on Windows. Unavailable in this environment.": "backend.adlxStub",
  "Mock display (non-Windows stub)": "backend.mockDisplay",
  "Mock display 2": "backend.mockDisplay2",
  "Win32 gamma control is unavailable.": "backend.gammaUnavailable",
  "No active displays were enumerated.": "backend.noDisplays",
  "Unable to read the current gamma ramp.": "backend.gammaReadFailed",
  "SetDeviceGammaRamp failed on every display.": "backend.gammaSetFailed",
  "Failed to restore original gamma ramps.": "backend.gammaRestoreFailed",
  "AMD ADL saturation control is ready.": "backend.adlReady",
  "NVAPI digital vibrance (NvAPI_GetDVCInfo / NvAPI_SetDVCLevel) is ready.": "backend.nvapiReady",
  "ADLX runtime detected. Saturation is applied through the ADL compatibility path.":
    "backend.adlxPath",
  "ADLX runtime detected, but ADL saturation APIs are unavailable on this driver.":
    "backend.adlxNoApi",
  "amdadlx64.dll was not found.": "backend.adlxMissing",
};

export function backendMessageKey(detail: string): MessageKey | null {
  return EXACT[detail] ?? null;
}

export function gammaDisplayCount(detail: string): string | null {
  const match = /^Win32 SetDeviceGammaRamp on (\d+) display\(s\)\.$/.exec(detail);
  if (match?.[1]) return match[1];
  const targeted = /^Win32 SetDeviceGammaRamp on (.+)\.$/.exec(detail);
  return targeted?.[1] ?? null;
}
