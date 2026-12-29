"""Builds assets/known.bin, what the smart sorter knows. Usage: python3 -I make_db.py DOWNLOADS
Sources: tools/pack.txt (own work), anime-offline-database (ODbL), animethemes-moe-tracker (BSD-3), spotify-tracks-dataset (CC0),
TidyTuesday (CC0), rwd-billboard-data, npm pokemon (MIT), dariusk/corpora (CC0)"""
import json, csv, re, glob, sys, os, unicodedata, collections, zlib
D = sys.argv[1]; HERE = os.path.dirname(os.path.abspath(__file__))
def norm(s):
    s = unicodedata.normalize('NFKD', s.lower()); s = ''.join(c for c in s if not unicodedata.combining(c)).replace("'", '').replace('’', '')
    return ' '.join(re.findall(r'[^\W_]+', s))
clean = lambda s: re.sub(r'[\t\n\r|]+', ' ', s).strip()
pack = open(f'{HERE}/pack.txt', encoding='utf8').read().replace('Steins;Gate', 'Steins Gate')
cur, alias, kinds = None, {}, {}
for l in pack.splitlines():
    if l[:1] == '@': cur, k = l[1:].split('|'); kinds[cur] = k; alias[norm(cur)] = cur
    elif l[:2] == 'n ':
        for a in l[2:].split(';'):
            if len(norm(a)) >= 4: alias[norm(a)] = cur
out = [pack.rstrip()]
# ---- songs and who sings them
songs = collections.defaultdict(lambda: collections.Counter()); genre = {}
def song(t, a, p):
    t = re.split(r' - (?:\d{4}|remaster|live|radio|single|acoustic|from|mono|stereo|original|bonus|remix|feat|with|edit|extended|instrumental)', t, flags=re.I)[0]
    t = clean(re.sub(r'\s*[\(\[](?:feat|ft|with|from|remaster|live|\d{4}|bonus|deluxe|radio)[^\)\]]*[\)\]]', '', t, flags=re.I)); a = clean(re.split(r';| Featuring | feat\. | & (?=[A-Z])| x | X |, ', a)[0])
    if norm(t) and norm(a) and len(t) < 70 and len(a) < 50: songs[a][t] = max(songs[a][t], p)
albums = []
for r in csv.DictReader(open(f'{D}/sp114.csv', encoding='utf8')):
    if r['track_name']: song(r['track_name'], r['artists'], int(r['popularity'] or 0)); albums.append((r['album_name'], r['track_name'], r['artists'], r['track_genre']))
    genre.setdefault(norm(r['artists'].split(';')[0]), collections.Counter())[r['track_genre']] += 1
for r in csv.DictReader(open(f'{D}/spot.csv', encoding='utf8')): song(r['track_name'], r['track_artist'], int(r['track_popularity'] or 0)); albums.append((r['track_album_name'], r['track_name'], r['track_artist'], r['playlist_genre']))
for r in csv.DictReader(open(f'{D}/hot.csv', encoding='utf8')): song(r['title'], r['performer'], 100 - int(r['peak_pos']) // 2)
old = [f for f in glob.glob(f'{D}/billboard.csv')]
for f in old:
    for r in csv.DictReader(open(f, encoding='utf8')): song(r['song'], r['performer'], 100 - int(float(r['peak_position'])) // 2)
titles = collections.Counter(norm(t) for a in songs for t in songs[a]); words = collections.Counter(w for t in titles for w in set(t.split()))
common = lambda t: (len(t.split()) == 1 and (words[t] > 2 or len(t) < 5)) or titles[t] > 0 or all(words[w] > 25 for w in t.split()) and len(t.split()) < 4
# ---- anime: every title belongs to a series
def base(t):
    b = re.split(r'\s*(?:[:：]|\bseason\b|\bpart\b|\bmovie\b|\bgekijouban\b|\bOVA\b|\bspecials?\b|\bthe final\b|\b\d(?:st|nd|rd|th)\b|\s(?:II|III|IV|V)\b|\(|～|~| - )', t, maxsplit=1, flags=re.I)[0].strip()
    return b if len(norm(b)) >= 4 else t
def home(names):
    for n in names:
        w = norm(n).split()
        for k in range(len(w), 0, -1):
            a = ' '.join(w[:k])
            if a in alias and (k > 1 or len(a) >= 6 or k == len(w)): return alias[a]
english = {}
series = {}  # name -> set of titles
themes = []
def put(cat, names):
    s = series.setdefault(cat, set())
    for n in names:
        n = clean(n or '')
        if 3 < len(n) < 80 and re.search(r'[a-zA-Z\u3040-\u30ff\u4e00-\u9fff]{3}', n): s.add(n)
where = {}
for f in sorted(glob.glob(f'{D}/th/data/*.json')):
    d = json.load(open(f, encoding='utf8'))
    if not isinstance(d, dict): continue
    t = d['title']; names = [x for x in (t['english'], t['romaji'], t['native']) if x]
    ser = [x['name'] for x in ((d.get('series') or {}).get('nodes') or [])]
    names = [re.sub(r'\s*\((?:TV|\d{4})\)', '', n) for n in names]
    cat = home(ser[:1] + names) or (ser[0] if len(ser) == 1 else None) or where.get(norm(base(names[0]))) or base(names[0])
    if cat not in kinds and norm(cat) in where: cat = where[norm(cat)]
    for n in names: where.setdefault(norm(base(n)), cat)
    put(cat, names + [base(n) for n in names])
    for a in d['animethemes']:
        s = a.get('song') or {}
        if not s.get('title'): continue
        p = s.get('performances') or []; p = p.get('nodes', []) if isinstance(p, dict) else p
        who = [(x.get('artist') or {}).get('name') or x.get('as') or '' for x in p]
        who = [next((v for v in w.values() if isinstance(v, str)), '') if isinstance(w, dict) else w for w in who]
        for v in {s['title'].get('romaji'), s['title'].get('native')} - {None, ''}: themes.append((cat, clean(v), clean('/'.join(w for w in who[:4] if w))))
for a in json.load(open(f'{D}/anime.json', encoding='utf8'))['data']:
    n = [a['title']] + a.get('synonyms', []); m = (a.get('score') or {}).get('arithmeticMean', 0)
    if {'hentai', 'erotica', 'boobs in your face', 'adult', 'sex', 'pornography', 'uncensored'} & {t.lower() for t in a.get('tags', [])}: continue
    cat = home([a['title']]) or where.get(norm(base(a['title'])))
    if not cat:
        if a['type'] == 'SPECIAL' or m < 5.5: continue
        cat = base(a['title'])
        if norm(cat) in where: cat = where[norm(cat)]
        where[norm(cat)] = cat
    # A name in English, if there is one
    if cat not in kinds and cat not in english:
        en = lambda t: 0 if {'na', 'wa', 'ni', 'wo', 'ga', 'dake', 'desu', 'kara', 'de', 'ken', 'mo'} & set(norm(t).split()) else sum(words[w] > 20 for w in norm(t).split()) / max(1, len(norm(t).split()))
        best = max([x for x in n if x.isascii() and 3 < len(x) < 45 and not re.search(r'[\[\]]|season|\d(?:st|nd|rd|th)', x, re.I)] or [cat], key=lambda t: (en(base(t)), -len(t)))
        english[cat] = base(best) if en(cat) < 0.5 and en(base(best)) >= 0.5 and len(norm(base(best)).split()) > 1 else cat
    put(cat, [x for x in n if not re.search(r'[\u0400-\u04ff\u0590-\u06ff\u0e00-\u0e7f]', x)][:12])
show = lambda c: english.get(c, c)
out.append('!anime'); owner = {}
for c, t in series.items():
    for x in t: owner.setdefault(norm(x), c)
count = [0, 0, 0, 0]
for c in sorted(series):
    keep = sorted({x for x in series[c] if owner[norm(x)] == c}, key=norm)
    seen, line = set(), []
    for x in keep:
        k = norm(x)
        if k in seen or (k in alias and c in kinds): continue
        if any(k.startswith(s + ' ') for s in seen if len(s.split()) > 1): continue  # "Naruto Movie 3" is covered by the shorter name
        seen.add(k); line.append(('?' if common(k) else '') + x)
    if line: out.append(show(c) + '\t' + '\t'.join(line)); count[0] += len(line)
out.append('!themes'); seen = set()
for c, t, a in sorted(themes):
    k = (c, norm(t))
    if k in seen or not norm(t): continue
    seen.add(k); out.append(f"{show(c)}\t{'?' if common(norm(t)) or len(norm(t)) < 6 else ''}{t}\t{a}"); count[1] += 1
# ---- games on Steam with many players
out.append('!games')
for r in csv.DictReader(open(f'{D}/games.csv', encoding='utf8')):
    n = clean(re.sub(r'[™®]', '', r['game'])); k = norm(n)
    if int(re.match(r'[\d,]+', r['owners'])[0].replace(',', '')) >= 200000 and not common(k) and len(k) > 6 and not home([n]) and not re.search(r'demo|dlc|soundtrack|server|sdk|beta|test', k): out.append(f"{base(n)}\t{n}"); count[2] += 1
# ---- songs from soundtracks whose album names a series
out.append('!albums'); seen = set()
for al, t, a, g in albums:
    k = norm(al); c = next((alias[m] for m in alias if len(m) >= 6 and (' ' + m + ' ') in (' ' + k + ' ') and m not in ('persona', 'bleach', 'christmas', 'fallout')), None) if re.search(r'soundtrack|ost\b|score|original|game|anime|theme|music from|piano|cover|lofi', k) else None
    t = clean(re.sub(r'\s*[\(\[][^\)\]]*[\)\]]| - .*', '', t))
    if c and kinds[c] in ('anime', 'game', 'film') and len(norm(t)) > 5 and (c, norm(t)) not in seen: seen.add((c, norm(t))); out.append(f"{c}\t{'?' if common(norm(t)) or titles[norm(t)] > 1 else ''}{t}"); count[3] += 1
# ---- characters
poke = json.load(open(f'{D}/poke/package/data/en.json')); out.append('!pokemon'); out.append('\t'.join(p for p in poke if len(p) > 5 and words[norm(p)] < 2))
# ---- everything else: singer, style, titles
out.append('!songs'); n = 0
G = {'classical': 'classical', 'piano': 'classical', 'opera': 'classical', 'anime': 'anime', 'disney': 'film'}
for a in sorted(songs, key=norm):
    t = songs[a]; g = genre.get(norm(a)); g = g.most_common(1)[0][0] if g else ''
    out.append(f"{a}\t{G.get(g, 'music')}\t" + '\t'.join(x for x, _ in t.most_common(60))); n += min(60, len(t))
data = '\n'.join(out).encode('utf8'); z = zlib.compress(data, 9)
open(f'{HERE}/../assets/known.bin', 'wb').write(z)
print('anime titles', count[0], 'series', len(series), 'themes', count[1], 'games', count[2], 'album songs', count[3], 'songs', n, 'artists', len(songs)); print(len(data), len(z))
