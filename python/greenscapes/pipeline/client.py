"""Google Gemini API client helpers for the Greenscapes VLM stage.

Shared infrastructure of the pipeline's Gemini calls (paper Sec. "Top-down
Layout Generation and Instance Extraction"): client construction from the
environment, permissive safety settings, and the retrying image-generation
wrapper used by the layout, dot-annotation, and heatmap stages.

The default request parameters below are the paper's settings: model
"gemini-3-pro-image-preview", resolution "1K", aspect ratio "1:1", 5 retries.
"""

from __future__ import annotations

import logging
import os
import time
from pathlib import Path
from typing import Any

from dotenv import load_dotenv
from google import genai
from google.genai import types
from PIL import Image

logger = logging.getLogger(__name__)

# Paper settings, shared by every Gemini call in the pipeline.
DEFAULT_MODEL = "gemini-3-pro-image-preview"
DEFAULT_RESOLUTION = "1K"
DEFAULT_ASPECT_RATIO = "1:1"
DEFAULT_RETRIES = 5

# Request timeout in milliseconds (image generation on large prompts is slow).
REQUEST_TIMEOUT_MS = 600 * 1000


def make_client() -> genai.Client:
    """Build a `google.genai.Client` from the environment.

    Loads a `.env` file via python-dotenv, then reads the API key from
    GOOGLE_API_KEY, falling back to the GEMINI_API_KEY alias. The client is
    configured with a 600 s request timeout.

    Raises:
        RuntimeError: if neither environment variable is set.
    """
    load_dotenv()
    api_key = os.getenv("GOOGLE_API_KEY") or os.getenv("GEMINI_API_KEY")
    if not api_key:
        raise RuntimeError(
            "No Gemini API key found. Set GOOGLE_API_KEY (or the GEMINI_API_KEY "
            "alias) in the environment or in a .env file."
        )
    return genai.Client(
        api_key=api_key,
        http_options={"timeout": REQUEST_TIMEOUT_MS},
    )


def get_safety_settings() -> list[Any]:
    """Get permissive safety settings for the Google API.

    Returns:
        List of SafetySetting objects configured to block none.
    """
    return [
        types.SafetySetting(
            category=types.HarmCategory.HARM_CATEGORY_DANGEROUS_CONTENT,
            threshold=types.HarmBlockThreshold.BLOCK_NONE,
        ),
        types.SafetySetting(
            category=types.HarmCategory.HARM_CATEGORY_HARASSMENT,
            threshold=types.HarmBlockThreshold.BLOCK_NONE,
        ),
        types.SafetySetting(
            category=types.HarmCategory.HARM_CATEGORY_HATE_SPEECH,
            threshold=types.HarmBlockThreshold.BLOCK_NONE,
        ),
        types.SafetySetting(
            category=types.HarmCategory.HARM_CATEGORY_SEXUALLY_EXPLICIT,
            threshold=types.HarmBlockThreshold.BLOCK_NONE,
        ),
    ]


def generate_image_with_retry(
    client: genai.Client,
    user_prompt: str,
    input_image: Image.Image,
    output_path: Path,
    model: str = DEFAULT_MODEL,
    aspect_ratio: str = DEFAULT_ASPECT_RATIO,
    resolution: str = DEFAULT_RESOLUTION,
    safety_settings: list[Any] | None = None,
    retries: int = DEFAULT_RETRIES,
    log: logging.Logger | None = None,
) -> Image.Image:
    """Generate an image using the Google API with retry logic.

    Sends `user_prompt` plus `input_image` as an image-edit request and saves
    the first inline-image part of the response to `output_path`. Failed
    attempts are retried after a fixed 2 second sleep.

    Args:
        client: Google genai client instance (see `make_client`).
        user_prompt: Text prompt for image generation.
        input_image: Input image to edit.
        output_path: Path to save the generated image.
        model: Model name to use (e.g., "gemini-3-pro-image-preview").
        aspect_ratio: Aspect ratio string (e.g., "1:1").
        resolution: Resolution string (e.g., "1K").
        safety_settings: Safety settings for the API; defaults to
            `get_safety_settings()`.
        retries: Number of retry attempts.
        log: Logger to use; defaults to this module's logger.

    Returns:
        Generated PIL Image.

    Raises:
        RuntimeError: If all retry attempts fail or no image is found in the
            response.
    """
    log = log or logger
    if safety_settings is None:
        safety_settings = get_safety_settings()
    last_error: Exception | None = None

    for attempt in range(retries):
        try:
            response = client.models.generate_content(
                model=model,
                contents=[user_prompt, input_image],
                config=types.GenerateContentConfig(
                    response_modalities=["IMAGE"],
                    image_config=types.ImageConfig(
                        aspect_ratio=aspect_ratio,
                        image_size=resolution,
                    ),
                    safety_settings=safety_settings,
                ),
            )

            if response.parts is None:
                raise RuntimeError(
                    "No image found in response parts. "
                    "Response may contain only text or be empty."
                )

            # Accept the first part that carries inline image data.
            image_found = False
            for part in response.parts:
                if part.text is None and part.inline_data is not None:
                    image_found = True
                    generated_image = part.as_image()
                    generated_image.save(output_path)
                    log.info(f"Successfully generated image: {output_path}")
                    return generated_image

            if not image_found:
                error_msg = "Model response did not include an image output."
                for idx, part in enumerate(response.parts):
                    log.error(
                        f"Part {idx}: text={part.text is not None}, "
                        f"inline_data={part.inline_data is not None}"
                    )
                raise RuntimeError(f"{error_msg}\nResponse: {response}")

        except Exception as e:
            last_error = e
            # 4xx responses (other than 429 rate limits) are deterministic:
            # the same request will fail the same way, so retrying only burns
            # the budget. The common case is a bad key — say so directly.
            code = getattr(e, "code", None)
            if isinstance(code, int) and 400 <= code < 500 and code != 429:
                hint = (
                    " — check GOOGLE_API_KEY / GEMINI_API_KEY in your .env"
                    if "api key" in str(e).lower()
                    else ""
                )
                raise RuntimeError(
                    f"Non-retryable API error during image generation{hint}: {e}"
                ) from e
            log.warning(
                f"Image generation attempt {attempt + 1}/{retries} failed: {e}"
            )
            if attempt < retries - 1:
                log.info("Retrying image generation after 2 seconds...")
                time.sleep(2)
            else:
                log.error(f"All {retries} attempts failed. Last error: {e}")
                raise RuntimeError(
                    f"Failed to generate image after {retries} attempts. "
                    f"Last error: {e}"
                ) from last_error

    raise RuntimeError(
        f"Failed to generate image after {retries} attempts. "
        f"Last error: {last_error}"
    ) from last_error
