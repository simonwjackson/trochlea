"""A small program in place of yt-dlp, for the tests of `stream`. It takes the same arguments, asks nobody, and does
what the file say.json in its cache tells it. It writes down what it was asked."""
import json
import os
import sys
import time

from .extractor.youtube import YoutubeIE
from .extractor.youtube.jsc._builtin.ejs import EJSBaseJCP
from .version import KIND, __version__


def note(cache, name, what):
    with open(os.path.join(cache, name), 'a') as log:
        log.write(json.dumps(what) + '\n')


def formats(server, expires):
    where = 'short' if KIND == 'breaks-off' else 'whole'
    address = lambda name: f'{server}{where}?expire={expires}&itag={name}'
    picture = {'protocol': 'https', 'acodec': 'none', 'dynamic_range': 'SDR', 'fps': 30}
    return [
        {**picture, 'format_id': '134', 'vcodec': 'avc1.4D401E', 'width': 640, 'height': 360, 'url': address('134')},
        {**picture, 'format_id': '399', 'vcodec': 'av01.0.08M.08', 'width': 1920, 'height': 1080, 'url': address('399')},
        {'format_id': '251', 'protocol': 'https', 'vcodec': 'none', 'acodec': 'opus', 'language': 'en',
         'language_preference': 10, 'url': address('251')},
    ]


def main(arguments):
    if arguments == ['--version']:
        print(__version__)
        sys.exit(0)
    cache = arguments[arguments.index('--cache-dir') + 1]
    with open(os.path.join(cache, 'say.json')) as told:
        say = json.load(told)
    note(cache, 'asked', {
        'version': __version__, 'arguments': arguments,
        'prepared': EJSBaseJCP._ENABLE_PREPROCESSED_PLAYER_CACHE, 'captions': YoutubeIE._SUBTITLE_FORMATS})
    time.sleep(say.get('sleeps', 0))
    for client in ('first', 'second'):
        YoutubeIE()._extract_player_response(client, cache, say)
    if KIND == 'finds-nothing':
        sys.exit('ERROR: [youtube] inv0001cloc: nothing found')
    short = 'player_skip=webpage' in ' '.join(arguments)
    if 'error' in say and (short or not say.get('only_short')):
        sys.exit(say['error'])
    # Whoever plays what comes out of this says which files the server has.
    print(json.dumps(say.get('formats') or formats(say['server'], say['expires'])))


if KIND == 'does-not-start':
    raise RuntimeError('this version is broken')
