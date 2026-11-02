import { Picture, Slide } from "@slideglance/components";

// Four online videos, one in each quarter of the slide, each started by a press: a provider the
// built-in list holds, a host it does not, a plain http address, and a subdomain of a provider.
export default function Videos() {
  return (
    <Slide layout="title" key="videos">
      <Picture key="provider" src="img/poster.png" geometry="rect" descr="Provider"
               video="https://player.vimeo.com/video/76979871"
               frame={{ x: "1cm", y: "1cm", width: "14cm", height: "7.5cm" }} />
      <Picture key="other" src="img/poster.png" geometry="rect" descr="Other host"
               video="https://videos.example.org/clip"
               frame={{ x: "18cm", y: "1cm", width: "14cm", height: "7.5cm" }} />
      <Picture key="plain" src="img/poster.png" geometry="rect" descr="Plain http"
               video="http://player.vimeo.com/video/2"
               frame={{ x: "1cm", y: "10cm", width: "14cm", height: "7.5cm" }} />
      <Picture key="subdomain" src="img/poster.png" geometry="rect" descr="Subdomain"
               video="https://www.youtube-nocookie.com/embed/abc"
               frame={{ x: "18cm", y: "10cm", width: "14cm", height: "7.5cm" }} />
    </Slide>
  );
}
