# MLB highlight clips of chosen plays that show the whole play from the high home camera
# (docs/calibration/2026-12-26-first-base-double-plays.md). Input: a Savant statcast_search CSV
# of the plays. Output CSV: game, plate appearance, date, event, exit speed, description,
# headline, mp4. Usage: python3 -I analysis/video/find_first_base_dp_clips.py <plays.csv> <out.csv>
import concurrent.futures, csv, json, sys, urllib.request

API = 'https://statsapi.mlb.com/api/v1/game/'


def get(url):
    for _ in range(3):
        try:
            return json.load(urllib.request.urlopen(url, timeout=30))
        except (OSError, ValueError):
            continue
    return {}


def clips(plays):
    """The highlight of each play in one game, matched by the play id of its pitches."""
    pk = plays[0]['game_pk']
    items = ((get(f'{API}{pk}/content').get('highlights') or {}).get('highlights') or {}).get('items', [])
    films = {}
    for item in items:
        mp4 = [p['url'] for p in item.get('playbacks', []) if p['url'].endswith('.mp4')]
        if item.get('guid') and mp4:
            films[item['guid']] = (item.get('headline'), mp4[0])
    if not films:
        return []
    at_bats = {p['atBatIndex'] + 1: p for p in get(f'{API}{pk}/playByPlay').get('allPlays', [])}
    found = []
    for play in plays:
        for event in at_bats.get(int(play['at_bat_number']), {}).get('playEvents', []):
            if event.get('playId') in films:
                found.append((play, *films[event['playId']]))
    return found


games = {}
for play in csv.DictReader(open(sys.argv[1], encoding='utf-8-sig')):
    games.setdefault(play['game_pk'], []).append(play)
with concurrent.futures.ThreadPoolExecutor(16) as pool, open(sys.argv[2], 'w', newline='') as out:
    writer = csv.writer(out)
    for found in pool.map(clips, games.values()):
        for play, headline, mp4 in found:
            writer.writerow([play[k] for k in ('game_pk', 'at_bat_number', 'game_date', 'events', 'launch_speed')]
                            + [play['des'].replace('\n', ' '), headline, mp4])
