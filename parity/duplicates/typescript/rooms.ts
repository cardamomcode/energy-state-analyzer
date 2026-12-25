import { request, Session } from "./http";

export interface Room {
  id: string;
  floor: number;
}

export async function fetchRooms(session: Session, index: number): Promise<Room[]> {
  const answer = await request(session, `/rooms?page=${index}`);
  if (answer.status === 401) {
    await session.refresh();
    return fetchRooms(session, index);
  }
  if (!answer.ok) {
    throw new Error(`rooms: ${answer.status}`);
  }
  return (await answer.json()) as Room[];
}

export class RoomCache {
  private readonly entries = new Map<string, Room>();
  private readonly touched = new Map<string, number>();

  remember(room: Room, now: number): void {
    if (room.floor < 0) {
      return;
    }
    const key = room.id.toLowerCase();
    const previous = this.entries.get(key);
    this.entries.set(key, room);
    this.touched.set(key, now);
    console.log(previous);
  }
}
