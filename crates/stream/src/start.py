"""Starts yt-dlp for Trochlea: python -I -c THIS FOLDER ask|prepare ARGUMENTS...

It switches on two things that yt-dlp has and does not offer, and ends at the first refusal of YouTube. A later
yt-dlp may not have them any more. Then everything still works, and is slower.
"""
import sys

REFUSED = 7  # the same number stands in ask.rs


def change(what):
    """A part of yt-dlp that is not there any more is no reason to stop."""
    try:
        what()
    except Exception as why:
        print(f'WARNING: a switch is gone: {type(why).__name__}', file=sys.stderr)


def keep_the_prepared_player():
    # YouTube's player script takes QuickJS seconds to read. What it learned from it fits every video.
    from yt_dlp.extractor.youtube.jsc._builtin.ejs import EJSBaseJCP
    EJSBaseJCP._ENABLE_PREPROCESSED_PLAYER_CACHE = True


def write_few_caption_addresses():
    # The app has its captions from the watch page. For some videos yt-dlp would write 23,000 addresses.
    from yt_dlp.extractor.youtube import YoutubeIE
    YoutubeIE._SUBTITLE_FORMATS = ('json3',)


def stop_at_a_refusal():
    # Otherwise yt-dlp could go on and ask in the name of another program.
    from yt_dlp.extractor.youtube import YoutubeIE
    ask = YoutubeIE._extract_player_response

    def ask_once(self, *a, **k):
        answer = ask(self, *a, **k)
        state = (answer or {}).get('playabilityStatus') or {}
        if 'not a bot' in (state.get('reason') or ''):
            print('ERROR: YouTube says: not a bot', file=sys.stderr, flush=True)
            raise SystemExit(REFUSED)
        return answer

    YoutubeIE._extract_player_response = ask_once


def prepare(yt_dlp, arguments):
    """Reads YouTube's current player once, so that the next lookup does not have to. Asks for no video."""
    from yt_dlp.extractor.youtube.jsc.provider import JsChallengeRequest, JsChallengeType, NChallengeInput
    with yt_dlp.YoutubeDL(yt_dlp.parse_options(arguments).ydl_opts) as program:
        site = program.get_info_extractor('Youtube')
        site.initialize()
        settings = site._download_ytcfg('tv_samsung', None)
        player = site._extract_player_url(settings, client='tv_samsung')
        if not player:
            raise SystemExit('ERROR: YouTube names no player')
        puzzle = NChallengeInput(player_url=player, challenges=['ZdZIqFPQK-Ty8wId'])
        if not site._jsc_director.bulk_solve([JsChallengeRequest(type=JsChallengeType.N, input=puzzle)]):
            raise SystemExit('ERROR: the puzzle of the player was not solved')


folder, job, arguments = sys.argv[1], sys.argv[2], sys.argv[3:]
sys.path.insert(0, folder)
import yt_dlp  # noqa: E402

if arguments != ['--version']:
    for switch in (keep_the_prepared_player, write_few_caption_addresses, stop_at_a_refusal):
        change(switch)
if job == 'prepare':
    prepare(yt_dlp, arguments)
else:
    yt_dlp.main(arguments)
