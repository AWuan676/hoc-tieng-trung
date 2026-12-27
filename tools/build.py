# Tạo js/words.js, strokes/*.json và fonts/*.woff2. Cách dùng: python -X utf8 tools/build.py <thư mục tải về>
import sys, json, re, shutil, pathlib, collections
from concurrent.futures import ThreadPoolExecutor
src = pathlib.Path(sys.argv[1]); root = pathlib.Path(__file__).parent.parent
lessons, words = [], []
for line in (root/'tools/words.txt').read_text('utf8').splitlines():
    if line.startswith('#'):
        n, t = line[1:].split('|'); lessons.append(t); assert int(n) == len(lessons); continue
    f = line.split('|'); assert len(f) == 7, line
    words.append([len(lessons)] + f)
dup = [w for w, c in collections.Counter(w[1] for w in words).items() if c > 1]; assert not dup, dup
(root/'js/words.js').write_text('// Tạo tự động từ tools/words.txt\nwindow.LESSONS = ' + json.dumps(lessons, ensure_ascii=False) +
  ';\nwindow.WORDS = [\n' + ',\n'.join(json.dumps(w, ensure_ascii=False) for w in words) +
  '\n].map(([lesson, zh, py, hv, vi, ex, exPy, exVi]) => ({ lesson, zh, py, hv, vi, ex, exPy, exVi }));\n', 'utf8')
chars = sorted({c for w in words for c in w[1]})
for c in chars: shutil.copy(src/'package'/f'{c}.json', root/'strokes'/f'{ord(c):x}.json')
from fontTools import subset
text = ''.join((root/p).read_text('utf8') for p in ['js/words.js', 'index.html', 'js/app.js'] if (root/p).exists())
zh = ''.join(sorted(set(re.findall(r'[\u3000-\u9fff\uff00-\uffef]', text)) | set('一二三四五六七八九十，。！？')))
latin = ''.join(map(chr, [*range(0x20,0x7f), *range(0xa0,0x250), *range(0x300,0x324), *range(0x1ea0,0x1efa), *range(0x2010,0x2027), 0x20ab]))
def sub(a):
    name, out, t = a
    subset.main([str(src/name), f'--text={t}', '--flavor=woff2', '--layout-features=*', f'--output-file={root}/fonts/{out}'])
with ThreadPoolExecutor(4) as ex:
    list(ex.map(sub, [('wenkai.ttf','wenkai.woff2',zh), ('alegreya.ttf','alegreya.woff2',latin), ('as-r.ttf','alegreya-sans.woff2',latin), ('as-b.ttf','alegreya-sans-bold.woff2',latin)]))
print(len(words), 'từ', collections.Counter(w[0] for w in words), len(chars), 'chữ')
