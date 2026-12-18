import { listen } from '@tauri-apps/api/event';

export async function listenEvent<T>(
  event: string,
  cb: (payload: T) => void,
): Promise<() => void> {
  return listen<T>(event, (e) => cb(e.payload));
}
