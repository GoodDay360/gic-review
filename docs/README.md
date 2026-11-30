# Let an AI create quizzes, interactive reviews and videos for you

You can give an AI assistant (ChatGPT, Claude, Gemini, …) your course material, for example a few
PDF files, and let it create **quizzes** and **interactive reviews** (and add **videos**) in GIC Review for you,
through the API.

## What you need

| What | Where to get it |
|---|---|
| **API base URL** | `https://gic-review.onrender.com/api` |
| **API key** | Dashboard → **API key** → *Create API key*. Tick `quizzes:write`, `reviews:write` and/or `videos:write`, and pick a short expiry. It is shown only once, so copy it. |
| **Category** and **subject** | Dashboard → **Categories** / **Subjects**. They must already exist (only humans can create them), and they must be yours or shared with you. Use their *slug* (the short name in the link, e.g. `i4` and `hci`). |
| **The guides** | [`AI-HOW-ADD-QUIZ.md`](AI-HOW-ADD-QUIZ.md), [`AI-HOW-ADD-INTERACTIVE-REVIEW.md`](AI-HOW-ADD-INTERACTIVE-REVIEW.md) and, for videos, [`AI-HOW-ADD-VIDEO.md`](AI-HOW-ADD-VIDEO.md) in this folder. They tell the AI exactly which API calls to make. |

### Giving the guides to the AI

The AI must be able to read the two guides. Either:

- **Attach them** to the chat as files, together with your PDFs (works everywhere), or
- **Link them**, if this repository is public, using the *raw* file links:
  - `https://raw.githubusercontent.com/GoodDay360/gic-review/main/docs/AI-HOW-ADD-QUIZ.md`
  - `https://raw.githubusercontent.com/GoodDay360/gic-review/main/docs/AI-HOW-ADD-INTERACTIVE-REVIEW.md`
  - `https://raw.githubusercontent.com/GoodDay360/gic-review/main/docs/AI-HOW-ADD-VIDEO.md`

  A link to a **private** repository won't work: the AI can't open it.

## Prompt template: quizzes and interactive reviews

Attach your lesson files (and the two guides), then send:

```text
API base URL: https://gic-review.onrender.com/api
API key: <your-api-key>
Category: <category-slug>        (e.g. i4)
Subject: <subject-slug>  (e.g. hci)
New Interactive Review Title: <new-title>
New Quiz Title: <new-title>

Read the attached files and use them to create a quiz and an interactive review in
GIC Review. 

Follow the instructions from:
https://github.com/GoodDay360/gic-review/blob/main/docs/AI-HOW-ADD-INTERACTIVE-REVIEW.md
https://github.com/GoodDay360/gic-review/blob/main/docs/AI-HOW-ADD-QUIZ.md

- Make sure it covers all the lessons and is not too short for both interactive reviews and quizzes.
- For interactive review, you can generate some images or use some images from files and generate visual explanations to make it easy to prepare for the exam.
- For a quiz, you can generate some images or use some images from files. Inside the quiz there should be more than just questions and answers, there should be handwritten exercises too.
- Keep everything unpublished (draft). I will review it and publish it myself (if it is already public, no need to change it to draft).
- When you are done, tell me the quiz and review IDs and titles.
```

Change the last three lines as you like. For example, ask for one quiz per chapter, a
specific number of questions, another language, or let it publish directly.

Tip: the server can take up to a minute to wake up after being idle (free hosting). If the AI
reports a timeout on its first request, tell it to simply try again.

## Prompt template: videos

Videos are separate from quizzes and reviews: use this prompt on its own, with a key that has
`videos:write`. There are **two options**; you can use one or both:

- **Option 1: upload video files** (the usual way). The AI uploads your files; the site puts
  them on its YouTube channel and creates the video page by itself.
- **Option 2 (optional): add a video that is already on YouTube** by its link, for example a
  video from another channel, or one you uploaded in YouTube Studio. Nothing is uploaded.

In the template, Option 2 is commented out (lines starting with `#`). To use it, remove the `#`;
to skip Option 1, delete its lines.

Video files are large, so for uploads use an AI that can read files on your computer and run
code (for example Claude Code or another coding agent), and give it the file paths. A normal
chat window usually can't take a video file. For YouTube links, any AI works.

```text
API base URL: https://gic-review.onrender.com/api
API key: <your-api-key>
Category: <category-slug>        (e.g. i4)
Subject: <subject-slug>  (e.g. hci)

Add these videos to the subject in GIC Review.

Follow the instructions from:
https://github.com/GoodDay360/gic-review/blob/main/docs/AI-HOW-ADD-VIDEO.md

Option 1: upload these video files (on my computer):
- /path/to/lecture-1.mp4 → title: <title>
- /path/to/lecture-2.mp4 → title: <title>

# Option 2 (optional): add these videos that are already on YouTube, by link (no upload):
# - https://www.youtube.com/watch?v=<id> → title: <title, or leave empty to use the YouTube title>

- Give each video a short description of what it covers.
- Ignore lines starting with #.
- Video should be easy to understand for beginner.
- Video should have animation, and visual that easy to understand.
- If file uploads aren't available on the server, stop and tell me instead of guessing.
- Keep everything unpublished (draft). I will check and publish them myself. (if it is already public, no need to change it to draft).
- When you are done, tell me the video IDs and titles.
```

YouTube may take a few minutes to process a new upload before
it plays; that's normal. All managers share a daily YouTube upload limit (about 6 uploads a
day). Adding videos by link doesn't count towards it.

## After the AI is done

1. Open the dashboard: the new quiz is under **Quizzes**, the review under **Interactive
   reviews**, videos under **Videos**, all as drafts.
2. Check them with **Preview** / *Play*, fix anything you don't like, then click **Publish**.

## Keep your API key safe

- Anyone with the key can add and edit content in your categories and subjects. Only paste it into
  AI tools you trust.
- Give the key only the permissions the job needs and a short expiry.
- When you're done, or if the key leaks, **revoke** or **regenerate** it in Dashboard → API key.
  The old key stops working immediately.
