//! Some v5100 Vorbis files end with a separate empty EOS packet. lewton
//! reports EndOfPacket for that packet. Do not mask damaged audio elsewhere.
use std::{fs::File,io::{Read,Seek,SeekFrom,BufReader,Result,ErrorKind::InvalidData}};
use lewton::{VorbisError, audio::AudioReadError, inside_ogg::OggStreamReader};
pub struct Decoder500 {
    pub stream:OggStreamReader<BufReader<File>>,
    eos:Option<u64>,
    frames:u64,
    pub empty_eos:bool,
}
impl Decoder500{
    pub fn open(path:&std::path::Path)->Result<Self>{
        let mut f=File::open(path)?;
        let mut h=[0;28];
        f.read_exact(&mut h)?;
        let serial=h[14..18].to_vec();
        f.seek(SeekFrom::End(-28))?;
        f.read_exact(&mut h)?;
        let eos=(&h[..6]==b"OggS\x00\x04" && h[26..]==[1,0] && h[14..18]==serial[..])
            .then(||u64::from_le_bytes(h[6..14].try_into().unwrap()));
        f.rewind()?;
        let stream=OggStreamReader::new(BufReader::new(f)).map_err(|_|InvalidData)?;
        if !(1..=2).contains(&stream.ident_hdr.audio_channels)||!(8000..=48000).contains(&stream.ident_hdr.audio_sample_rate){return Err(InvalidData.into())}
        Ok(Self{stream,eos,frames:0,empty_eos:false})
    }
    pub fn next500(&mut self)->Result<Option<Vec<i16>>>{
        match self.stream.read_dec_packet_itl(){
            Ok(Some(pcm))=>{
                self.frames+=pcm.len() as u64/u64::from(self.stream.ident_hdr.audio_channels);
                Ok(Some(pcm))
            },
            Ok(None)=>Ok(None),
            Err(VorbisError::BadAudio(AudioReadError::EndOfPacket))
              if self.frames>0 && self.eos.is_some_and(|end|end>=self.frames && end-self.frames<128)=>{
                if !matches!(self.stream.read_dec_packet_itl(),Ok(None)){return Err(InvalidData.into())}
                self.empty_eos=true;
                Ok(None)
            },
            Err(_)=>Err(InvalidData.into())
        }
    }
}
