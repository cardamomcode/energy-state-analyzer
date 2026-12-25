// Three clients that were written by copying the one before.

import { request, Session } from "./http";

export interface User {
  id: string;
  name: string;
}

// A whole function that the other two clients repeat.
export async function fetchUsers(session: Session, page: number): Promise<User[]> {
  const response = await request(session, `/users?page=${page}`);
  if (response.status === 401) {
    await session.refresh();
    return fetchUsers(session, page);
  }
  if (!response.ok) {
    throw new Error(`users: ${response.status}`);
  }
  return (await response.json()) as User[];
}

export class UserCache {
  private readonly entries = new Map<string, User>();

  // Differs from the other caches as a whole; the three statements in the middle do not.
  remember(user: User, now: number): void {
    const key = user.id.toLowerCase();
    const previous = this.entries.get(key);
    this.entries.set(key, user);
    this.touched.set(key, now);
    if (previous === undefined) {
      this.created += 1;
    }
  }

  private readonly touched = new Map<string, number>();
  private created = 0;
}
