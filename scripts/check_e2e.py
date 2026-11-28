"""End-to-end check of a built Heritara: open an older GEDCOM file, edit, undo, save as GEDCOM 7, reopen and export to 5.5.1, on copies of a made-up sample.

It drives the app's own window commands through its --check mode (one JSON command per line on
stdin, one JSON reply per line on stdout), and checks each step's effect on disk, not only the reply.
It only touches the copies it makes in the work folder. Standard library only, so it runs on any test machine.

Usage:
  python scripts/check_e2e.py --app <path to the Heritara executable> --work <new empty folder>
    macOS:   --app Heritara.app/Contents/MacOS/Heritara
    Windows: --app Heritara.exe
    Linux:   --app heritara (or the AppImage)
  Leave out --sample to use the made-up sample below. Leave out --work to use a new temporary folder.
"""
# Template from the tariq-project-standards skill. Keep the helpers; replace the marked section with the app's checks.
import argparse, hashlib, json, shutil, subprocess, sys, tempfile
from pathlib import Path

# --- Fill in for this app ----------------------------------------------------------------------------
APP_NAME = 'Heritara'
SAMPLE_NAME = 'Lindqvist.ged'
# A made-up GEDCOM 5.5.1 tree in Windows-1252 ("ANSI") with CRLF line ends. Never real or personal data.
SAMPLE_TEXT = '\r\n'.join([
    '0 HEAD', '1 SOUR OLDAPP', '1 GEDC', '2 VERS 5.5.1', '2 FORM LINEAGE-LINKED', '1 CHAR ANSI',
    '0 @i1@ INDI', '1 NAME Zoë /Lindqvist/', '1 SEX F', '1 BIRT', '2 DATE 12 MAR 1890', '2 PLAC Malmö',
    '1 FAMS @f1@',
    '0 @i2@ INDI', '1 NAME Håkan /Lindqvist/', '1 SEX M', '1 FAMS @f1@',
    '0 @i3@ INDI', '1 NAME Ingrid /Lindqvist/', '1 SEX F', '1 BIRT', '2 DATE ABT 1915', '1 FAMC @f1@',
    '0 @f1@ FAM', '1 HUSB @i2@', '1 WIFE @i1@', '1 CHIL @i3@', '1 MARR', '2 DATE 1912',
    '0 TRLR', '',
])
SAMPLE_BYTES = SAMPLE_TEXT.encode('cp1252')
# -----------------------------------------------------------------------------------------------------

failures = []


def check(name, ok, detail=''):
    """Print PASS or FAIL for one step and remember failures."""
    print(('PASS ' if ok else 'FAIL ') + name + (f' -- {detail}' if detail and not ok else ''))
    if not ok:
        failures.append(name)


class App:
    """The app in --check mode. call() sends one window command and returns (ok, reply or error)."""

    def __init__(self, exe):
        self.proc = subprocess.Popen([exe, '--check'], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                     stderr=subprocess.DEVNULL, text=True, encoding='utf-8')
        self.ready = json.loads(self.proc.stdout.readline() or '{}').get('ready', '')

    def call(self, cmd, **kw):
        self.proc.stdin.write(json.dumps({'cmd': cmd, 'args': kw}) + '\n')
        self.proc.stdin.flush()
        line = self.proc.stdout.readline()
        if not line:
            return False, 'the app stopped'
        reply = json.loads(line)
        return ('ok' in reply), reply.get('ok', reply.get('error'))

    def close(self, timeout=30):
        self.proc.stdin.close()
        return self.proc.wait(timeout)


def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()


def make_work_folder(path):
    """Use a new temporary folder, or the given one only if it's new or empty, so real files are never touched."""
    if path is None:
        return Path(tempfile.mkdtemp(prefix='check_e2e_'))
    work = Path(path)
    if work.exists() and any(work.iterdir()):
        sys.exit(f'Work folder must be new or empty: {work}')
    work.mkdir(parents=True, exist_ok=True)
    return work


parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
parser.add_argument('--app', required=True, help='Path to the Heritara executable')
parser.add_argument('--sample', help='Sample file to copy; default is the made-up sample in this script')
parser.add_argument('--work', help='New or empty work folder; default is a new temporary folder')
args = parser.parse_args()

work = make_work_folder(args.work)
copy = work / (Path(args.sample).name if args.sample else SAMPLE_NAME)
if args.sample:
    shutil.copyfile(args.sample, copy)
else:
    copy.write_bytes(SAMPLE_BYTES)
orig = sha(copy)
print(f'Work folder: {work}')

# --- App checks: replace with this app's steps -------------------------------------------------------
exe = Path(args.app).resolve()
beside = sorted(p.name for p in exe.parent.iterdir())
app = App(str(exe))
check('App starts in check mode', app.ready.startswith(APP_NAME + ' v'), app.ready)
print(f'App: {app.ready}')


def names(snap):
    return sorted(f"{p['given']} {p['surname']}" for p in snap['people'])


def person(snap, given):
    return next(p for p in snap['people'] if p['given'] == given)


# Open the older file: converted in memory, original untouched, accents read from Windows-1252.
ok, snap = app.call('tree_open', path=str(copy))
check('Open 5.5.1 file', ok, snap)
if ok:
    up = snap.get('upgrade') or {}
    check('File is converted from 5.5.1', up.get('fromVersion') == '5.5.1', up)
    check('Converted tree has no file path (original is kept)', snap['path'] is None, snap['path'])
    check('Accented names read from ANSI', names(snap) == ['Håkan Lindqvist', 'Ingrid Lindqvist', 'Zoë Lindqvist'], names(snap))
    check('Conversion lists the character set', any('Windows-1252' in c or 'ANSI' in c for c in up.get('changes', [])), up.get('changes'))
check('Original file is unchanged after open', sha(copy) == orig)

ok, err = app.call('tree_save')
check('Save without a path is refused', not ok and 'Choose where' in str(err), err)

# Edit: add a child with a typed date, undo, redo.
ok, added = app.call('person_add', edit={'given': 'Nils', 'surname': 'Berg', 'sex': 'M',
                                         'birth': {'date': '2 February 1917', 'place': 'Lund'},
                                         'death': {'date': '', 'place': ''}})
check('Add Person', ok, added)
nils = added['id'] if ok else ''
if ok:
    check('Tree is marked as edited', added['snapshot']['dirty'] is True)
    check('Typed date is stored as a GEDCOM date', person(added['snapshot'], 'Nils')['birth']['date'] == '2 FEB 1917',
          person(added['snapshot'], 'Nils')['birth'])
zoe = person(snap, 'Zoë')['id']
ok, s2 = app.call('link_child', parent=zoe, child={'existing': nils}, family=None)
check('Add Child', ok, s2)
if ok:
    check('Child is in a family of the parent', any(nils in f['children'] and zoe in f['partners'] for f in s2['families']))
ok, s3 = app.call('tree_undo')
check('Undo Add Child', ok and not any(nils in f['children'] for f in s3['families']), s3 if not ok else '')
ok, s3 = app.call('tree_redo')
check('Redo Add Child', ok and any(nils in f['children'] for f in s3['families']), s3 if not ok else '')

# Save as GEDCOM 7.
new = work / 'Lindqvist 7.ged'
ok, s4 = app.call('tree_save_as', path=str(new.with_suffix('')))
check('Save As adds .ged and saves', ok and new.is_file(), s4 if not ok else '')
if ok and new.is_file():
    data = new.read_bytes()
    text = data.decode('utf-8')
    check('Saved file is GEDCOM 7 in UTF-8', '2 VERS 7.0' in text and 'Zoë' in text and not data.startswith(b'\xef\xbb\xbf'))
    check('Saved file has the edit', '2 FEB 1917' in text and 'Nils /Berg/' in text)
    check('Tree is clean after save', s4['dirty'] is False and s4['upgrade'] is None)
check('Original file is unchanged after save', sha(copy) == orig)
check('No temporary save files left', not list(work.glob('.*.saving')), list(work.glob('.*')))

# Reopen the saved file: opens as it is.
ok, s5 = app.call('tree_open', path=str(new))
check('Reopen saved file as GEDCOM 7', ok and s5['upgrade'] is None and len(s5['people']) == 4, s5 if not ok else '')
saved_sha = sha(new)

# Export to 5.5.1.
ok, err = app.call('tree_export_551', path=str(new))
check('Export over the open file is refused', not ok and sha(new) == saved_sha, err)
export = work / 'Lindqvist 551.ged'
ok, notes = app.call('tree_export_551', path=str(export))
check('Export as GEDCOM 5.5.1', ok and export.is_file(), notes)
if export.is_file():
    data = export.read_bytes()
    check('Export is 5.5.1, UTF-8 with BOM, CRLF only',
          data.startswith(b'\xef\xbb\xbf') and b'2 VERS 5.5.1\r\n' in data and data.count(b'\n') == data.count(b'\r\n'))
    check('Export has the people', 'Zoë /Lindqvist/' in data.decode('utf-8-sig') and 'Nils /Berg/' in data.decode('utf-8-sig'))
ok, s6 = app.call('tree_state')
check('Export leaves the open tree clean', ok and s6['dirty'] is False and s6['path'] == str(new), s6)
ok, s7 = app.call('tree_open', path=str(export))
check('Exported file reads back with the same people', ok and len(s7['people']) == 4 and (s7.get('upgrade') or {}).get('fromVersion') == '5.5.1', s7 if not ok else '')

# Delete, save, undo: the file changes only on save.
app.call('tree_open', path=str(new))
ok, s8 = app.call('person_remove', id=nils)
check('Delete Person', ok and len(s8['people']) == 3, s8 if not ok else '')
check('File is unchanged before save', sha(new) == saved_sha)
ok, _ = app.call('tree_save')
check('Save writes the deletion', ok and 'Nils' not in new.read_text(encoding='utf-8'))
ok, s9 = app.call('tree_undo')
check('Undo after save brings the person back and marks the tree edited', ok and len(s9['people']) == 4 and s9['dirty'] is True)

ok, err = app.call('no_such_command')
check('Unknown command is refused', not ok)
check('App exits cleanly', app.close() == 0)

check('Original sample copy is unchanged', sha(copy) == orig)
check('Work folder holds only the expected files',
      sorted(p.name for p in work.iterdir()) == sorted([copy.name, new.name, export.name]),
      sorted(p.name for p in work.iterdir()))
check('Nothing was written beside the app', sorted(p.name for p in exe.parent.iterdir()) == beside)
# -----------------------------------------------------------------------------------------------------

print(f'RESULT: {"FAIL" if failures else "PASS"} ({len(failures)} failed)')
sys.exit(1 if failures else 0)
