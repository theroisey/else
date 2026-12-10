//! The login-code email: an engraved-stationery letter.
//!
//! Email-safe on purpose: tables, inline styles, a serif font stack and no web fonts,
//! SVG, script or remote content. The crest and the guilloché ground travel inside the
//! message as inline `cid:` images, so no client blocks them. Clients that drop
//! background images show the plain paper colour instead.

use lettre::Message;
use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};

use super::mailer::MailError;
use super::otp::Delivery;

const CREST: &[u8] = include_bytes!("mail/crest.png");
const GUILLOCHE: &[u8] = include_bytes!("mail/guilloche.png");

/// Subject, plain-text and HTML bodies of one login-code email.
pub struct Rendered {
    pub subject: String,
    pub text: String,
    pub html: String,
}

/// Fixed wording for one language. Brand words are literal capitals, never
/// `text-transform`, so Turkish casing cannot turn "Roisey" into "ROİSEY".
struct Copy {
    lang: &'static str,
    subject: &'static str,
    /// Salutation with the name; `{}` is the escaped name.
    dear: &'static str,
    /// Salutation when the name is empty.
    dear_anon: &'static str,
    lead: &'static str,
    code_label: &'static str,
    validity: &'static str,
    warning: &'static str,
    closing: &'static str,
    footer_why: &'static str,
    footer_only: &'static str,
}

fn copy(locale: &str) -> &'static Copy {
    match locale {
        "tr" => &TR,
        "ro" => &RO,
        "de" => &DE,
        "fr" => &FR,
        _ => &EN,
    }
}

static TR: Copy = Copy {
    lang: "tr",
    subject: "Roisey Else giriş kodunuz",
    dear: "Sayın {},",
    dear_anon: "İyi günler,",
    lead: "Else hesabınıza giriş için talep ettiğiniz tek kullanımlık kod aşağıdadır.",
    code_label: "GİRİŞ KODUNUZ",
    validity: "On dakika süreyle geçerlidir.",
    warning: "Bu kodu kimseyle paylaşmayınız; Roisey Else, kodunuzu hiçbir koşulda sizden talep etmez. \
              Bu talebi siz yapmadıysanız iletiyi dikkate almamanız yeterlidir; hesabınızda herhangi bir değişiklik olmayacaktır.",
    closing: "Saygılarımızla,",
    footer_why: "Bu ileti, Else hesabınız için yapılan giriş talebi üzerine gönderilmiştir.",
    footer_only: "Roisey Else, yalnızca giriş kodları için ileti gönderir.",
};

static EN: Copy = Copy {
    lang: "en",
    subject: "Your Roisey Else sign-in code",
    dear: "Dear {},",
    dear_anon: "Good day,",
    lead: "Below is the one-time code you requested to sign in to your Else account.",
    code_label: "YOUR SIGN-IN CODE",
    validity: "Valid for ten minutes.",
    warning: "Please do not share this code with anyone; Roisey Else will never ask you for it. \
              If you did not make this request, you may disregard this message; no change will be made to your account.",
    closing: "With kind regards,",
    footer_why: "This message was sent in response to a sign-in request for your Else account.",
    footer_only: "Roisey Else sends email only for sign-in codes.",
};

static RO: Copy = Copy {
    lang: "ro",
    subject: "Codul de conectare Roisey Else",
    dear: "Bună ziua, {},",
    dear_anon: "Bună ziua,",
    lead: "Mai jos găsiți codul unic pe care l-ați solicitat pentru a vă conecta la contul Else.",
    code_label: "CODUL DE CONECTARE",
    validity: "Valabil timp de zece minute.",
    warning: "Vă rugăm să nu divulgați acest cod nimănui; Roisey Else nu vi-l va solicita niciodată. \
              Dacă nu ați făcut această solicitare, puteți ignora mesajul; contul dumneavoastră nu va suferi nicio modificare.",
    closing: "Cu stimă,",
    footer_why: "Acest mesaj a fost trimis ca răspuns la o solicitare de conectare la contul dumneavoastră Else.",
    footer_only: "Roisey Else trimite e-mailuri numai pentru codurile de conectare.",
};

static DE: Copy = Copy {
    lang: "de",
    subject: "Ihr Roisey Else Anmeldecode",
    dear: "Guten Tag {},",
    dear_anon: "Guten Tag,",
    lead: "nachfolgend finden Sie den einmaligen Code, den Sie für die Anmeldung bei Ihrem Else-Konto angefordert haben.",
    code_label: "IHR ANMELDECODE",
    validity: "Zehn Minuten gültig.",
    warning: "Bitte geben Sie diesen Code an niemanden weiter; Roisey Else wird Sie niemals danach fragen. \
              Falls Sie diese Anfrage nicht gestellt haben, können Sie diese Nachricht unbeachtet lassen; an Ihrem Konto wird nichts geändert.",
    closing: "Mit freundlichen Grüßen",
    footer_why: "Diese Nachricht wurde aufgrund einer Anmeldeanfrage für Ihr Else-Konto versandt.",
    footer_only: "Roisey Else versendet E-Mails ausschließlich für Anmeldecodes.",
};

static FR: Copy = Copy {
    lang: "fr",
    subject: "Votre code de connexion Roisey Else",
    dear: "Bonjour {},",
    dear_anon: "Bonjour,",
    lead: "Veuillez trouver ci-dessous le code à usage unique que vous avez demandé pour vous connecter à votre compte Else.",
    code_label: "VOTRE CODE DE CONNEXION",
    validity: "Valable dix minutes.",
    warning: "Ne communiquez ce code à personne\u{a0}; Roisey Else ne vous le demandera jamais. \
              Si vous n’êtes pas à l’origine de cette demande, vous pouvez ignorer ce message\u{a0}; aucune modification ne sera apportée à votre compte.",
    closing: "Bien cordialement,",
    footer_why: "Ce message a été envoyé à la suite d’une demande de connexion à votre compte Else.",
    footer_only: "Roisey Else n’envoie d’e-mails que pour les codes de connexion.",
};

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

const SERIF: &str = "'Cormorant Garamond',Baskerville,'Hoefler Text',Didot,Garamond,Georgia,serif";

/// Renders the letter. `name` is the recipient's display name (escaped here);
/// `code` must already be validated by the caller.
pub fn render(locale: &str, name: &str, code: &str) -> Rendered {
    let c = copy(locale);
    let name = name.trim();
    let dear_text = if name.is_empty() {
        c.dear_anon.to_owned()
    } else {
        c.dear.replace("{}", name)
    };
    let dear_html = if name.is_empty() {
        c.dear_anon.to_owned()
    } else {
        c.dear.replace("{}", &esc(name))
    };
    let text = format!(
        "ROISEY · Else\n\n{dear_text}\n\n{lead}\n\n{label}: {code}\n{validity}\n\n{warning}\n\n{closing}\nRoisey\n\n--\n{why}\n{only}\n",
        lead = c.lead,
        label = c.code_label,
        validity = c.validity,
        warning = c.warning,
        closing = c.closing,
        why = c.footer_why,
        only = c.footer_only,
    );
    let html = format!(
        r##"<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="light only">
<meta name="supported-color-schemes" content="light only">
<title>{subject}</title>
<style>
@media (max-width: 560px) {{
  .outer {{ padding: 22px 12px !important; }}
  .sheet-in {{ padding: 44px 26px 40px !important; }}
  .code {{ font-size: 38px !important; letter-spacing: 10px !important; padding-left: 10px !important; }}
  .lead {{ font-size: 17px !important; }}
}}
</style>
</head>
<body background="cid:guilloche" style="margin:0;padding:0;background:#ece5d6 url('cid:guilloche') repeat;background-size:180px 180px;-webkit-text-size-adjust:100%;">
<div style="display:none;max-height:0;overflow:hidden;opacity:0;color:transparent;mso-hide:all;">{label_lc}: {code} · {validity}&#8199;&#847;&#8199;&#847;&#8199;&#847;&#8199;&#847;&#8199;&#847;&#8199;&#847;</div>
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="background:#ece5d6;">
<tr><td align="center" class="outer" background="cid:guilloche" style="background-color:#ece5d6;background-image:url('cid:guilloche');background-repeat:repeat;background-size:180px 180px;padding:56px 16px 48px;">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="max-width:540px;">
<tr><td style="background:#fbf8f1;border:1px solid #c7b48a;padding:7px;">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0">
<tr><td class="sheet-in" align="center" style="border:1px solid #e4d9c0;padding:56px 54px 50px;">
<img src="cid:crest" width="132" height="132" alt="Roisey" style="display:block;border:0;width:132px;height:132px;margin:0 auto;">
<p style="margin:16px 0 0;font-family:{SERIF};font-size:13px;letter-spacing:7px;color:#1f3a2e;padding-left:7px;">ROISEY</p>
<p style="margin:6px 0 0;font-family:{SERIF};font-style:italic;font-size:15px;letter-spacing:1px;color:#a8894f;">Else</p>
<table role="presentation" cellpadding="0" cellspacing="0" border="0" style="margin:22px auto 40px;">
<tr>
<td style="width:56px;border-top:1px solid #c7b48a;font-size:0;line-height:0;">&nbsp;</td>
<td style="padding:0 12px;font-family:Georgia,serif;font-size:9px;line-height:1;color:#a8894f;">&#9670;</td>
<td style="width:56px;border-top:1px solid #c7b48a;font-size:0;line-height:0;">&nbsp;</td>
</tr>
</table>
<p style="margin:0 0 18px;text-align:left;font-family:{SERIF};font-size:19px;line-height:1.5;color:#1f2a24;">{dear_html}</p>
<p class="lead" style="margin:0 0 40px;text-align:left;font-family:{SERIF};font-size:18px;line-height:1.7;color:#3a3a33;">{lead}</p>
<p style="margin:0 0 16px;font-family:{SERIF};font-size:11px;letter-spacing:5px;color:#a8894f;padding-left:5px;">{label}</p>
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0">
<tr><td align="center" style="border-top:1px solid #c7b48a;border-bottom:1px solid #c7b48a;padding:4px 0;">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0">
<tr><td align="center" style="border-top:1px solid #e4d9c0;border-bottom:1px solid #e4d9c0;padding:24px 0 22px;">
<div class="code" style="font-family:{SERIF};font-size:46px;line-height:1;letter-spacing:14px;padding-left:14px;color:#1f3a2e;font-variant-numeric:lining-nums;font-feature-settings:'lnum' 1;">{code}</div>
</td></tr>
</table>
</td></tr>
</table>
<p style="margin:16px 0 44px;font-family:{SERIF};font-style:italic;font-size:16px;color:#6b6252;">{validity}</p>
<p style="margin:0 0 40px;text-align:left;font-family:{SERIF};font-size:16px;line-height:1.7;color:#6b6252;">{warning}</p>
<p style="margin:0;text-align:left;font-family:{SERIF};font-size:17px;line-height:1.6;color:#3a3a33;">{closing}</p>
<p style="margin:4px 0 0;text-align:left;font-family:{SERIF};font-style:italic;font-size:24px;line-height:1.3;color:#1f3a2e;">Roisey</p>
</td></tr>
</table>
</td></tr>
<tr><td align="center" style="padding:30px 24px 0;">
<p style="margin:0 0 10px;font-family:{SERIF};font-size:11px;letter-spacing:5px;color:#8a7b5c;padding-left:5px;">ROISEY &nbsp;&middot;&nbsp; ELSE</p>
<p style="margin:0;font-family:{SERIF};font-style:italic;font-size:13.5px;line-height:1.6;color:#8a7b5c;">{why}<br>{only}</p>
</td></tr>
</table>
</td></tr>
</table>
</body>
</html>
"##,
        lang = c.lang,
        subject = c.subject,
        label_lc = sentence_case(c.code_label, c.lang),
        lead = c.lead,
        label = c.code_label,
        validity = c.validity,
        warning = c.warning,
        closing = c.closing,
        why = c.footer_why,
        only = c.footer_only,
    );
    Rendered {
        subject: c.subject.to_owned(),
        text,
        html,
    }
}

/// "GİRİŞ KODUNUZ" to "Giriş kodunuz" for the inbox preview line.
fn sentence_case(caps: &str, lang: &str) -> String {
    let lower: String = if lang == "tr" {
        caps.chars()
            .map(|ch| match ch {
                'I' => "ı".to_owned(),
                'İ' => "i".to_owned(),
                c => c.to_lowercase().collect(),
            })
            .collect()
    } else {
        caps.to_lowercase()
    };
    let mut it = lower.chars();
    match it.next() {
        Some(first) => {
            let head: String = if lang == "tr" && first == 'i' {
                "İ".to_owned()
            } else {
                first.to_uppercase().collect()
            };
            head + it.as_str()
        }
        None => String::new(),
    }
}

/// Builds the MIME message: plain text alternative to an HTML part related to the
/// two inline images.
pub fn message(from: &Mailbox, d: &Delivery) -> Result<Message, MailError> {
    if d.code.len() != 6 || !d.code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(MailError("invalid code".into()));
    }
    let to: Mailbox =
        d.to.parse()
            .map_err(|_| MailError("invalid recipient".into()))?;
    let r = render(&d.locale, &d.name, &d.code);
    let png = ContentType::parse("image/png").map_err(|e| MailError(e.to_string()))?;
    let html = MultiPart::related()
        .singlepart(SinglePart::html(r.html))
        .singlepart(Attachment::new_inline("crest".into()).body(CREST.to_vec(), png.clone()))
        .singlepart(Attachment::new_inline("guilloche".into()).body(GUILLOCHE.to_vec(), png));
    Message::builder()
        .from(from.clone())
        .to(to)
        .subject(r.subject)
        .multipart(
            MultiPart::alternative()
                .singlepart(SinglePart::plain(r.text))
                .multipart(html),
        )
        .map_err(|e| MailError(e.to_string()))
}

/// The formatted message, for tests and previews.
pub fn message_bytes(from: &str, d: &Delivery) -> Result<Vec<u8>, MailError> {
    let from: Mailbox = from
        .parse()
        .map_err(|_| MailError("invalid sender".into()))?;
    Ok(message(&from, d)?.formatted())
}
