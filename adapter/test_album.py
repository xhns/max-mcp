import unittest
from types import SimpleNamespace
from unittest.mock import AsyncMock, patch

import album
from max_mcp_server.errors import InvalidArgument


class AlbumTests(unittest.IsolatedAsyncioTestCase):
    async def test_one_send_with_all_images(self):
        adapter = SimpleNamespace(send=AsyncMock(return_value="message"))
        obj = SimpleNamespace(
            d=SimpleNamespace(
                adapter=adapter,
                settings=SimpleNamespace(upload_path="unused", upload_max_bytes=1000),
            ),
            _message=AsyncMock(return_value={"id": 1}),
        )
        image = SimpleNamespace(name="a.png", data=b"\x89PNG\r\n\x1a\n" + b"a" * 10)
        with patch.object(album, "read_upload", return_value=image):
            result = await album.max_send_album(obj, 1, ["a.png", "b.png"])
        self.assertEqual(result["count"], 2)
        self.assertEqual(len(adapter.send.await_args.kwargs["files"]), 2)
        adapter.send.assert_awaited_once()

    async def test_bad_second_file_prevents_send(self):
        adapter = SimpleNamespace(send=AsyncMock())
        obj = SimpleNamespace(
            d=SimpleNamespace(
                adapter=adapter,
                settings=SimpleNamespace(upload_path="unused", upload_max_bytes=1000),
            )
        )
        image = SimpleNamespace(name="a.png", data=b"\x89PNG\r\n\x1a\n" + b"a" * 10)
        with patch.object(
            album, "read_upload", side_effect=[image, InvalidArgument("bad path")]
        ):
            with self.assertRaises(InvalidArgument):
                await album.max_send_album(obj, 1, ["a.png", "bad"])
        adapter.send.assert_not_awaited()

    async def test_count_limit(self):
        with self.assertRaises(InvalidArgument):
            await album.max_send_album(None, 1, ["a"] * 11)
