from scrapling import Response

with open("snapshot.html", "rb") as f:
    page = Response(f.read())

found = False
for script in page.css("script"):
    if script.text and "__UNIVERSAL_DATA_FOR_REHYDRATION__" in script.text:
        print("Found via script.text! Length:", len(script.text))
        found = True

if not found:
    print("Not found via script.text. Looking elsewhere...")
    for script in page.css("script"):
        content = script.html_content or script.text
        if content and "__UNIVERSAL_DATA_FOR_REHYDRATION__" in content:
            print("Found via html_content! Length:", len(content))
