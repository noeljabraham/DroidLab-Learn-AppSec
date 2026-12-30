FROM python:3.12-slim
WORKDIR /academy
COPY requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt
COPY apps/server apps/server
COPY apps/web/public/labs.json apps/web/public/
USER 65534:65534
CMD ["python","-m","uvicorn","apps.server.main:app","--host","0.0.0.0","--port","8787"]
