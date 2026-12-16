"""Local extension for the pinned MAX adapter."""

from typing import Annotated
from pydantic import Field
from max_mcp_server.adapter.base import OutgoingFile
from max_mcp_server.errors import InvalidArgument
from max_mcp_server.security.net import sniff_mime
from max_mcp_server.security.paths import read_upload
from max_mcp_server.tools.common import WriteSpec
from max_mcp_server.tools import write


async def max_send_album(
    self,
    chat_id: int,
    paths: Annotated[list[str], Field(min_length=2, max_length=10)],
    caption: Annotated[str | None, Field(max_length=4000)] = None,
    reply_to: int | None = None,
) -> dict:
    """Send 2–10 images from the upload directory as one message."""
    if not 2 <= len(paths) <= 10:
        raise InvalidArgument("An album requires 2–10 images")
    files = []
    remaining = self.d.settings.upload_max_bytes
    for path in paths:
        up = read_upload(path, self.d.settings.upload_path, max_bytes=remaining)
        remaining -= len(up.data)
        if not up.name.lower().endswith(write._PHOTO_EXT) or not sniff_mime(
            up.data[:16]
        ).startswith("image/"):
            raise InvalidArgument("Only images are supported")
        files.append(
            OutgoingFile(name=up.name, data=up.data, kind="photo", duration_ms=None)
        )
    msg = await self.d.adapter.send(
        chat_id,
        write._clean_text(caption, "caption") if caption else None,
        reply_to=reply_to,
        files=files,
    )
    return {"sent": await self._message(msg), "count": len(files)}


def main():
    write.WriteTools.max_send_album = max_send_album
    write.WRITE_TOOLS["max_send_album"] = (
        "MAX: send album",
        False,
        False,
        WriteSpec(sends=True),
        True,
    )
    write.WRITE_TOOL_NAMES = tuple(write.WRITE_TOOLS)
    from max_mcp_server.cli import main as cli_main

    raise SystemExit(cli_main())


if __name__ == "__main__":
    main()
