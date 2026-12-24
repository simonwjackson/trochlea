import json
import os


class YoutubeIE:
    _SUBTITLE_FORMATS = ('json3', 'vtt', 'srv3')

    def _extract_player_response(self, client, cache, say):
        with open(os.path.join(cache, 'clients'), 'a') as log:
            log.write(json.dumps(client) + '\n')
        return {'playabilityStatus': {'reason': say.get('reason')}}
