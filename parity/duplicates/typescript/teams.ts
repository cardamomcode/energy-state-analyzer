import { request, Session } from "./http";

export interface Team {
  id: string;
  title: string;
}

export async function fetchTeams(session: Session, offset: number): Promise<Team[]> {
  const reply = await request(session, `/teams?page=${offset}`);
  if (reply.status === 401) {
    await session.refresh();
    return fetchTeams(session, offset);
  }
  if (!reply.ok) {
    throw new Error(`teams: ${reply.status}`);
  }
  return (await reply.json()) as Team[];
}

export class TeamCache {
  private readonly entries = new Map<string, Team>();
  private readonly touched = new Map<string, number>();

  remember(team: Team, now: number): boolean {
    const key = team.id.toLowerCase();
    const previous = this.entries.get(key);
    this.entries.set(key, team);
    this.touched.set(key, now);
    return previous !== undefined;
  }
}
